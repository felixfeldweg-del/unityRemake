using System.Text.Json;

namespace MvpBench;

public static class Verification
{
    public static int Run()
    {
        var failures = new List<string>();
        void Check(bool condition, string name)
        {
            if (condition)
            {
                Console.WriteLine($"PASS {name}");
            }
            else
            {
                failures.Add(name);
                Console.WriteLine($"FAIL {name}");
            }
        }

        void CheckNear(float actual, float expected, string name, float tolerance = 0.001f)
        {
            Check(MathF.Abs(actual - expected) <= tolerance, $"{name} (expected {expected}, got {actual})");
        }

        var root = new GameObject(1, "root");
        var child = new GameObject(2, "child");
        var grandchild = new GameObject(3, "grandchild");
        child.SetParent(root);
        grandchild.SetParent(child);

        root.SetPosition(new Vec2(5f, 0f));
        child.SetPosition(new Vec2(1f, 0f));
        grandchild.SetPosition(new Vec2(2f, 0f));
        CheckNear(grandchild.Transform.WorldPosition.X, 8f, "nested world X");

        root.SetRotation(90f);
        CheckNear(grandchild.Transform.WorldPosition.X, 5f, "rotated nested world X");
        CheckNear(grandchild.Transform.WorldPosition.Y, 3f, "rotated nested world Y");

        root.SetPosition(new Vec2(10f, 0f));
        CheckNear(grandchild.Transform.WorldPosition.X, 10f, "moved root updates grandchild X");
        CheckNear(grandchild.Transform.WorldPosition.Y, 3f, "moved root keeps grandchild Y");

        var newRoot = new GameObject(4, "new-root");
        newRoot.SetPosition(new Vec2(100f, 0f));
        child.SetParent(newRoot);
        CheckNear(grandchild.Transform.WorldPosition.X, 103f, "reparent invalidates the moved subtree");

        var orderLog = new List<string>();
        var orderedWorld = new World();
        var orderedObject = new GameObject(10, "ordered");
        orderedObject.Add(new OrderComponent(orderLog));
        orderedWorld.AddRoot(orderedObject);
        orderedWorld.Tick(1f / 60f);
        Check(orderLog.SequenceEqual(new[] { "start", "update", "late" }), "start before update before late");
        orderLog.Clear();
        orderedObject.Active = false;
        orderedWorld.Tick(1f / 60f);
        Check(orderLog.Count == 0, "inactive object is skipped");

        var template = new SpawnTemplate("test", () =>
        {
            var gameObject = new GameObject(0, "pooled");
            gameObject.Add(new SpinComponent());
            gameObject.Add(new ShapeComponent());
            return gameObject;
        });
        var pool = new ScenePool(template, maxRetained: 4);
        GameObject first = pool.Rent();
        int firstGeneration = first.PoolGeneration;
        first.Transform.SetPosition(new Vec2(3f, 4f));
        ((SpinComponent)first.Components[0]).Checksum = 99f;
        pool.Return(first);
        Check(!pool.IsCurrent(first, firstGeneration), "returned handle is stale");

        bool doubleReturnThrew = false;
        try
        {
            pool.Return(first);
        }
        catch (InvalidOperationException)
        {
            doubleReturnThrew = true;
        }
        Check(doubleReturnThrew, "double return is rejected");

        GameObject second = pool.Rent();
        Check(ReferenceEquals(first, second), "pool reuses the retained instance");
        Check(second.PoolGeneration != firstGeneration, "generation changes on re-rent");
        Check(!pool.IsCurrent(first, firstGeneration), "old generation stays invalid");
        Check(second.Transform.Position.Equals(Vec2.Zero), "transform is reset on rent");
        Check(((SpinComponent)second.Components[0]).Checksum == 0f, "component state is reset on rent");

        var serializationWorld = new World();
        var serializationObject = new GameObject(7, "serialized");
        serializationObject.SetPosition(new Vec2(1f, 2f));
        serializationWorld.AddRoot(serializationObject);
        using var serializer = new SerializationBufferPool();
        int byteCount = serializer.Serialize(serializationWorld);
        using JsonDocument document = JsonDocument.Parse(serializer.WrittenMemory);
        Check(byteCount > 0, "serializer writes bytes");
        Check(document.RootElement.GetProperty("count").GetInt32() == 1, "serialized count");
        Check(document.RootElement.GetProperty("objects")[0].GetProperty("id").GetInt32() == 7, "serialized object id");
        CheckNear((float)document.RootElement.GetProperty("objects")[0].GetProperty("x").GetDouble(), 1f, "serialized position X");

        Console.WriteLine();
        Console.WriteLine(failures.Count == 0 ? "ALL CHECKS PASSED" : $"{failures.Count} CHECKS FAILED");
        return failures.Count == 0 ? 0 : 1;
    }

    private sealed class OrderComponent : Component
    {
        private readonly List<string> _log;

        public OrderComponent(List<string> log)
        {
            _log = log;
        }

        public override void OnStart() => _log.Add("start");
        public override void OnUpdate(float dt) => _log.Add("update");
        public override void OnLateUpdate(float dt) => _log.Add("late");
    }
}
