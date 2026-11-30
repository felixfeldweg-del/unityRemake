namespace MvpBench;

public readonly struct Vec2 : IEquatable<Vec2>
{
    public readonly float X;
    public readonly float Y;

    public Vec2(float x, float y)
    {
        X = x;
        Y = y;
    }

    public static Vec2 Zero => new(0f, 0f);
    public static Vec2 One => new(1f, 1f);

    public static Vec2 operator +(Vec2 a, Vec2 b) => new(a.X + b.X, a.Y + b.Y);
    public static Vec2 operator -(Vec2 a, Vec2 b) => new(a.X - b.X, a.Y - b.Y);
    public static Vec2 operator *(Vec2 a, float scalar) => new(a.X * scalar, a.Y * scalar);

    public bool Equals(Vec2 other) => X.Equals(other.X) && Y.Equals(other.Y);
    public override bool Equals(object? obj) => obj is Vec2 other && Equals(other);
    public override int GetHashCode() => HashCode.Combine(X, Y);
    public override string ToString() => $"({X}, {Y})";
}

/// <summary>2D affine matrix: x' = A*x + C*y + E, y' = B*x + D*y + F.</summary>
public readonly struct Mat2D
{
    public readonly float A;
    public readonly float B;
    public readonly float C;
    public readonly float D;
    public readonly float E;
    public readonly float F;

    public Mat2D(float a, float b, float c, float d, float e, float f)
    {
        A = a;
        B = b;
        C = c;
        D = d;
        E = e;
        F = f;
    }

    public static Mat2D Identity => new(1f, 0f, 0f, 1f, 0f, 0f);

    public static Mat2D Compose(Vec2 position, float rotationDegrees, Vec2 scale)
    {
        float radians = rotationDegrees * (MathF.PI / 180f);
        float cos = MathF.Cos(radians);
        float sin = MathF.Sin(radians);
        return new Mat2D(cos * scale.X, sin * scale.X, -sin * scale.Y, cos * scale.Y, position.X, position.Y);
    }

    public static Mat2D Multiply(in Mat2D m, in Mat2D n)
    {
        return new Mat2D(
            m.A * n.A + m.C * n.B,
            m.B * n.A + m.D * n.B,
            m.A * n.C + m.C * n.D,
            m.B * n.C + m.D * n.D,
            m.A * n.E + m.C * n.F + m.E,
            m.B * n.E + m.D * n.F + m.F);
    }

    public Vec2 Transform(Vec2 point) => new(A * point.X + C * point.Y + E, B * point.X + D * point.Y + F);
}
