using System.Buffers;

namespace MvpBench;

public sealed class SpawnTemplate
{
    public string Name { get; }
    public Func<GameObject> Create { get; }

    public SpawnTemplate(string name, Func<GameObject> create)
    {
        Name = name;
        Create = create;
    }
}

/// <summary>
/// Scene-scoped pool. The key is an explicit SpawnTemplate because the engine
/// has no prefab asset system yet. A generation counter invalidates handles
/// held across a return/re-rent cycle.
/// </summary>
public sealed class ScenePool
{
    private readonly SpawnTemplate _template;
    private readonly Stack<GameObject> _free = new();
    private readonly HashSet<GameObject> _leased = new(ReferenceEqualityComparer.Instance);
    private readonly int _maxRetained;

    public long Rents { get; private set; }
    public long Returns { get; private set; }
    public long Hits { get; private set; }
    public long Misses { get; private set; }
    public int Retained => _free.Count;

    public ScenePool(SpawnTemplate template, int maxRetained = 1024)
    {
        _template = template;
        _maxRetained = maxRetained;
    }

    public GameObject Rent()
    {
        GameObject gameObject;
        if (_free.Count > 0)
        {
            gameObject = _free.Pop();
            Hits++;
        }
        else
        {
            gameObject = _template.Create();
            Misses++;
        }

        gameObject.PoolGeneration++;
        gameObject.Pooled = true;
        gameObject.ResetForPool();

        if (!_leased.Add(gameObject))
        {
            throw new InvalidOperationException("ScenePool: object is already leased.");
        }

        Rents++;
        return gameObject;
    }

    public bool Return(GameObject gameObject)
    {
        if (!_leased.Remove(gameObject))
        {
            throw new InvalidOperationException("ScenePool: double return or foreign object.");
        }

        gameObject.PrepareForPoolReturn();
        Returns++;

        if (_free.Count < _maxRetained)
        {
            _free.Push(gameObject);
            return true;
        }

        gameObject.Pooled = false;
        return false;
    }

    public bool IsCurrent(GameObject gameObject, int generation)
    {
        return gameObject.Pooled &&
               gameObject.PoolGeneration == generation &&
               _leased.Contains(gameObject);
    }

    public void Trim()
    {
        _free.Clear();
    }
}

public struct DrawCommand
{
    public int ObjectId;
    public Mat2D Matrix;
    public Vec2 Size;
}

/// <summary>
/// Per-frame CPU scratch for render commands. Buffers are retained between
/// frames; this pool must not hand buffers to in-flight GPU work.
/// </summary>
public sealed class RenderBufferPool
{
    private DrawCommand[] _buffer;
    private int _count;

    public RenderBufferPool(int initialCapacity = 16_384)
    {
        _buffer = ArrayPool<DrawCommand>.Shared.Rent(initialCapacity);
    }

    public int Count => _count;

    public void BeginFrame()
    {
        _count = 0;
    }

    public void Add(in DrawCommand command)
    {
        if (_count == _buffer.Length) Grow();
        _buffer[_count++] = command;
    }

    public ReadOnlySpan<DrawCommand> Commands => _buffer.AsSpan(0, _count);

    public void EndFrame()
    {
        // Keep the buffer for the next frame; only clear the count.
    }

    private void Grow()
    {
        DrawCommand[] next = ArrayPool<DrawCommand>.Shared.Rent(_buffer.Length * 2);
        Array.Copy(_buffer, next, _count);
        ArrayPool<DrawCommand>.Shared.Return(_buffer);
        _buffer = next;
    }

    public void Trim()
    {
        if (_buffer.Length <= 32_768) return;
        ArrayPool<DrawCommand>.Shared.Return(_buffer);
        _buffer = ArrayPool<DrawCommand>.Shared.Rent(16_384);
        _count = 0;
    }
}
