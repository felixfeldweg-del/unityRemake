using System.Buffers;
using System.Text.Json;

namespace MvpBench;

/// <summary>
/// ArrayPool-backed IBufferWriter. The large temporary buffer is reused across
/// saves instead of creating a new multi-megabyte array (LOH) every time.
/// </summary>
public sealed class PooledBufferWriter : IBufferWriter<byte>, IDisposable
{
    private byte[] _buffer;
    private int _written;

    public PooledBufferWriter(int initialCapacity = 64 * 1024)
    {
        _buffer = ArrayPool<byte>.Shared.Rent(initialCapacity);
    }

    public int WrittenCount => _written;
    public ReadOnlyMemory<byte> WrittenMemory => _buffer.AsMemory(0, _written);
    public ReadOnlySpan<byte> WrittenSpan => _buffer.AsSpan(0, _written);

    public void Advance(int count)
    {
        ArgumentOutOfRangeException.ThrowIfNegative(count);
        if (_written + count > _buffer.Length)
        {
            throw new InvalidOperationException("Advanced past the rented buffer.");
        }
        _written += count;
    }

    public Memory<byte> GetMemory(int sizeHint = 0)
    {
        Ensure(sizeHint);
        return _buffer.AsMemory(_written);
    }

    public Span<byte> GetSpan(int sizeHint = 0)
    {
        Ensure(sizeHint);
        return _buffer.AsSpan(_written);
    }

    public void Reset() => _written = 0;

    private void Ensure(int sizeHint)
    {
        if (sizeHint < 1) sizeHint = 1;
        if (_buffer.Length - _written >= sizeHint) return;

        int newSize = Math.Max(_buffer.Length * 2, _written + sizeHint);
        byte[] next = ArrayPool<byte>.Shared.Rent(newSize);
        Array.Copy(_buffer, next, _written);
        ArrayPool<byte>.Shared.Return(_buffer);
        _buffer = next;
    }

    public void Dispose()
    {
        if (_buffer.Length == 0) return;
        ArrayPool<byte>.Shared.Return(_buffer);
        _buffer = Array.Empty<byte>();
        _written = 0;
    }
}

/// <summary>Serializer-owned pool for save/load only, never the per-frame path.</summary>
public sealed class SerializationBufferPool : IDisposable
{
    private readonly PooledBufferWriter _buffer;
    private readonly Utf8JsonWriter _writer;

    public SerializationBufferPool(int initialCapacity = 64 * 1024)
    {
        _buffer = new PooledBufferWriter(initialCapacity);
        _writer = new Utf8JsonWriter(_buffer);
    }

    public int Serialize(World world)
    {
        _buffer.Reset();
        _writer.Reset(_buffer);

        ReadOnlySpan<GameObject> objects = world.Objects;
        _writer.WriteStartObject();
        _writer.WriteNumber("count", objects.Length);
        _writer.WriteStartArray("objects");

        for (int i = 0; i < objects.Length; i++)
        {
            GameObject gameObject = objects[i];
            _writer.WriteStartObject();
            _writer.WriteNumber("id", gameObject.Id);
            _writer.WriteString("name", gameObject.Name);
            _writer.WriteNumber("x", gameObject.Transform.Position.X);
            _writer.WriteNumber("y", gameObject.Transform.Position.Y);
            _writer.WriteEndObject();
        }

        _writer.WriteEndArray();
        _writer.WriteEndObject();
        _writer.Flush();
        return _buffer.WrittenCount;
    }

    public ReadOnlyMemory<byte> WrittenMemory => _buffer.WrittenMemory;

    public void Dispose()
    {
        _writer.Dispose();
        _buffer.Dispose();
    }
}
