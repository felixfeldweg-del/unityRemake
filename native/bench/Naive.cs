namespace MvpBench.Naive;

public sealed class NaiveVec2
{
    public float X;
    public float Y;

    public NaiveVec2(float x, float y)
    {
        X = x;
        Y = y;
    }
}

public sealed class NaiveMat2D
{
    public readonly float A;
    public readonly float B;
    public readonly float C;
    public readonly float D;
    public readonly float E;
    public readonly float F;

    public NaiveMat2D(float a, float b, float c, float d, float e, float f)
    {
        A = a;
        B = b;
        C = c;
        D = d;
        E = e;
        F = f;
    }

    public static NaiveMat2D Compose(NaiveVec2 position, float rotationDegrees, NaiveVec2 scale)
    {
        float radians = rotationDegrees * (MathF.PI / 180f);
        float cos = MathF.Cos(radians);
        float sin = MathF.Sin(radians);
        return new NaiveMat2D(cos * scale.X, sin * scale.X, -sin * scale.Y, cos * scale.Y, position.X, position.Y);
    }

    public static NaiveMat2D Multiply(NaiveMat2D m, NaiveMat2D n)
    {
        return new NaiveMat2D(
            m.A * n.A + m.C * n.B,
            m.B * n.A + m.D * n.B,
            m.A * n.C + m.C * n.D,
            m.B * n.C + m.D * n.D,
            m.A * n.E + m.C * n.F + m.E,
            m.B * n.E + m.D * n.F + m.F);
    }
}

public sealed class NaiveTransform
{
    public NaiveObject GameObject = null!;
    public readonly NaiveVec2 Position = new(0f, 0f);
    public float Rotation;
    public readonly NaiveVec2 Scale = new(1f, 1f);

    public NaiveMat2D WorldMatrix
    {
        get
        {
            NaiveMat2D local = NaiveMat2D.Compose(Position, Rotation, Scale);
            return GameObject.Parent is { } parent
                ? NaiveMat2D.Multiply(parent.Transform.WorldMatrix, local)
                : local;
        }
    }

    public NaiveVec2 WorldPosition
    {
        get
        {
            NaiveMat2D matrix = WorldMatrix;
            return new NaiveVec2(matrix.E, matrix.F);
        }
    }
}

public abstract class NaiveComponent
{
    public NaiveObject GameObject = null!;
    public bool Enabled = true;
    public bool Started;

    public virtual void OnStart() { }
    public virtual void OnUpdate(float dt) { }
    public virtual void OnLateUpdate(float dt) { }
}

public sealed class NaiveSpin : NaiveComponent
{
    public float DegreesPerSecond = 30f;
    public float Checksum;

    public override void OnUpdate(float dt)
    {
        NaiveTransform transform = GameObject.Transform;
        transform.Rotation += DegreesPerSecond * dt;
        NaiveVec2 first = transform.WorldPosition;
        NaiveVec2 second = transform.WorldPosition;
        Checksum += first.X + second.Y;
    }
}

public sealed class NaiveShape : NaiveComponent
{
    public float Checksum;

    public override void OnLateUpdate(float dt)
    {
        NaiveMat2D matrix = GameObject.Transform.WorldMatrix;
        Checksum += matrix.E + matrix.F + 1f;
    }
}

public sealed class NaiveObject
{
    public int Id;
    public string Name;
    public bool Active = true;
    public NaiveObject? Parent;
    public readonly List<NaiveObject> Children = new();
    public readonly List<NaiveComponent> Components = new();
    public readonly NaiveTransform Transform;

    public NaiveObject(int id, string name)
    {
        Id = id;
        Name = name;
        Transform = new NaiveTransform { GameObject = this };
    }

    public bool ActiveInHierarchy
    {
        get
        {
            NaiveObject? node = this;
            while (node is not null)
            {
                if (!node.Active) return false;
                node = node.Parent;
            }
            return true;
        }
    }
}

public sealed class NaiveWorld
{
    public readonly List<NaiveObject> Objects = new();

    public void Tick(float dt)
    {
        var active = Objects.Where(objectItem => objectItem.Active).ToList();

        foreach (NaiveObject gameObject in active)
        {
            foreach (NaiveComponent component in gameObject.Components.Where(component => component.Enabled && !component.Started))
            {
                component.Started = true;
                component.OnStart();
            }

            foreach (NaiveComponent component in gameObject.Components.Where(component => component.Enabled))
            {
                component.OnUpdate(dt);
            }
        }

        foreach (NaiveObject gameObject in active)
        {
            foreach (NaiveComponent component in gameObject.Components.Where(component => component.Enabled))
            {
                component.OnLateUpdate(dt);
            }
        }
    }
}
