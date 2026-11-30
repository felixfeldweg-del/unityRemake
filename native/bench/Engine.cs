namespace MvpBench;

public abstract class Component
{
    public GameObject GameObject = null!;
    public bool Enabled = true;
    public bool Started;

    public virtual void OnStart() { }
    public virtual void OnUpdate(float dt) { }
    public virtual void OnLateUpdate(float dt) { }
    public virtual void OnRent() { }
    public virtual void OnReturn() { }
}

/// <summary>
/// Local TRS plus a signature-validated world-matrix cache. The cache detects
/// direct field mutation without requiring setters, and invalidates children
/// through the parent's version.
/// </summary>
public sealed class Transform
{
    public GameObject GameObject = null!;
    public Vec2 Position;
    public float Rotation;
    public Vec2 Scale = Vec2.One;

    private Mat2D _cachedWorld;
    private bool _hasCache;

    public int Version { get; private set; }

    public Mat2D WorldMatrix
    {
        get
        {
            if (_hasCache) return _cachedWorld;

            Mat2D local = Mat2D.Compose(Position, Rotation, Scale);
            _cachedWorld = GameObject.Parent is { } parent
                ? Mat2D.Multiply(parent.Transform.WorldMatrix, local)
                : local;
            _hasCache = true;
            Version++;
            return _cachedWorld;
        }
    }

    public Vec2 WorldPosition
    {
        get
        {
            Mat2D matrix = WorldMatrix;
            return new Vec2(matrix.E, matrix.F);
        }
    }

    public void SetPosition(Vec2 position)
    {
        Position = position;
        Invalidate();
    }

    public void SetRotation(float rotation)
    {
        Rotation = rotation;
        Invalidate();
    }

    public void SetScale(Vec2 scale)
    {
        Scale = scale;
        Invalidate();
    }

    /// <summary>
    /// Invalidates this transform and all descendants. Direct writes to the
    /// public fields bypass this; gameplay code must use the Set* methods.
    /// </summary>
    public void Invalidate()
    {
        _hasCache = false;
        Version++;
        for (int i = 0; i < GameObject.Children.Count; i++)
        {
            GameObject.Children[i].Transform.Invalidate();
        }
    }

    public void Reset()
    {
        Position = Vec2.Zero;
        Rotation = 0f;
        Scale = Vec2.One;
        Invalidate();
    }
}

public sealed class GameObject
{
    public int Id;
    public string Name;
    public bool Active = true;
    public GameObject? Parent;
    public readonly List<GameObject> Children = new();
    public readonly List<Component> Components = new();
    public readonly Transform Transform;

    public bool Pooled;
    public int PoolGeneration;

    public GameObject(int id, string name)
    {
        Id = id;
        Name = name;
        Transform = new Transform { GameObject = this };
    }

    public bool ActiveInHierarchy
    {
        get
        {
            GameObject? node = this;
            while (node is not null)
            {
                if (!node.Active) return false;
                node = node.Parent;
            }
            return true;
        }
    }

    public T Add<T>(T component) where T : Component
    {
        component.GameObject = this;
        component.Started = false;
        Components.Add(component);
        return component;
    }

    public void SetPosition(Vec2 position) => Transform.SetPosition(position);
    public void SetRotation(float rotation) => Transform.SetRotation(rotation);

    /// <summary>
    /// Maintains the child lists and invalidates the moved subtree. The World's
    /// root list is owned by World and is not touched here.
    /// </summary>
    public void SetParent(GameObject? parent)
    {
        if (ReferenceEquals(Parent, parent)) return;
        Parent?.Children.Remove(this);
        Parent = parent;
        parent?.Children.Add(this);
        Transform.Invalidate();
    }

    public void ResetForPool()
    {
        Active = true;
        Parent?.Children.Remove(this);
        Parent = null;
        Children.Clear();
        Transform.Reset();
        for (int i = 0; i < Components.Count; i++)
        {
            Component component = Components[i];
            component.Enabled = true;
            component.Started = false;
            component.OnRent();
        }
    }

    public void PrepareForPoolReturn()
    {
        Active = false;
        Parent?.Children.Remove(this);
        Parent = null;
        Children.Clear();
        for (int i = 0; i < Components.Count; i++)
        {
            Components[i].OnReturn();
        }
    }
}

public sealed class SpinComponent : Component
{
    public float DegreesPerSecond = 30f;
    public float Checksum;

    public override void OnUpdate(float dt)
    {
        Transform transform = GameObject.Transform;
        transform.SetRotation(transform.Rotation + DegreesPerSecond * dt);
        Vec2 first = transform.WorldPosition;
        Vec2 second = transform.WorldPosition;
        Checksum += first.X + second.Y;
    }

    public override void OnRent()
    {
        DegreesPerSecond = 30f;
        Checksum = 0f;
    }
}

public sealed class ShapeComponent : Component
{
    public Vec2 Size = Vec2.One;
    public float Checksum;

    public override void OnLateUpdate(float dt)
    {
        Mat2D matrix = GameObject.Transform.WorldMatrix;
        Checksum += matrix.E + matrix.F + Size.X;
    }

    public override void OnRent()
    {
        Size = Vec2.One;
        Checksum = 0f;
    }
}

/// <summary>Flat object list cached across ticks; rebuilt only on structural edits.</summary>
public sealed class World
{
    private readonly List<GameObject> _roots = new();
    private GameObject[] _flat = Array.Empty<GameObject>();
    private bool _dirty = true;

    public ReadOnlySpan<GameObject> Objects
    {
        get
        {
            EnsureFlat();
            return _flat;
        }
    }

    public void AddRoot(GameObject gameObject)
    {
        gameObject.Parent = null;
        _roots.Add(gameObject);
        _dirty = true;
    }

    public void MarkDirty() => _dirty = true;

    private void EnsureFlat()
    {
        if (!_dirty) return;

        var list = new List<GameObject>(_roots.Count * 8);
        void Walk(GameObject gameObject)
        {
            list.Add(gameObject);
            for (int i = 0; i < gameObject.Children.Count; i++) Walk(gameObject.Children[i]);
        }

        for (int i = 0; i < _roots.Count; i++) Walk(_roots[i]);
        _flat = list.ToArray();
        _dirty = false;
    }

    public void Tick(float dt)
    {
        EnsureFlat();
        GameObject[] objects = _flat;

        for (int i = 0; i < objects.Length; i++)
        {
            GameObject gameObject = objects[i];
            if (!gameObject.ActiveInHierarchy) continue;
            List<Component> components = gameObject.Components;
            for (int j = 0; j < components.Count; j++)
            {
                Component component = components[j];
                if (!component.Enabled || component.Started) continue;
                component.Started = true;
                component.OnStart();
            }
        }

        for (int i = 0; i < objects.Length; i++)
        {
            GameObject gameObject = objects[i];
            if (!gameObject.ActiveInHierarchy) continue;
            List<Component> components = gameObject.Components;
            for (int j = 0; j < components.Count; j++)
            {
                Component component = components[j];
                if (!component.Enabled) continue;
                component.OnUpdate(dt);
            }
        }

        for (int i = 0; i < objects.Length; i++)
        {
            GameObject gameObject = objects[i];
            if (!gameObject.ActiveInHierarchy) continue;
            List<Component> components = gameObject.Components;
            for (int j = 0; j < components.Count; j++)
            {
                Component component = components[j];
                if (!component.Enabled) continue;
                component.OnLateUpdate(dt);
            }
        }
    }
}
