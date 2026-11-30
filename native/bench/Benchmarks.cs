using System.Diagnostics;
using System.Runtime;
using System.Runtime.InteropServices;
using System.Text.Json;
using MvpBench.Naive;

namespace MvpBench;

public sealed class Measurement
{
    public string Scenario { get; }
    public string Mode { get; }
    public long Ops { get; }
    public double Milliseconds { get; }
    public long AllocatedBytes { get; }
    public int Gen0 { get; }
    public int Gen1 { get; }
    public int Gen2 { get; }
    public double PauseMs { get; }
    public long WorkingSetBytes { get; }

    public Measurement(
        string scenario,
        string mode,
        long ops,
        double milliseconds,
        long allocatedBytes,
        int gen0,
        int gen1,
        int gen2,
        double pauseMs,
        long workingSetBytes)
    {
        Scenario = scenario;
        Mode = mode;
        Ops = ops;
        Milliseconds = milliseconds;
        AllocatedBytes = allocatedBytes;
        Gen0 = gen0;
        Gen1 = gen1;
        Gen2 = gen2;
        PauseMs = pauseMs;
        WorkingSetBytes = workingSetBytes;
    }

    public double BytesPerOp => Ops == 0 ? 0 : (double)AllocatedBytes / Ops;
    public long WorkingSetMb => WorkingSetBytes / (1024 * 1024);
}

public static class Benchmarks
{
    private const float Dt = 1f / 60f;
    private static long _sink;

    public static int Run(bool quick)
    {
        Console.WriteLine($"Runtime : {RuntimeInformation.FrameworkDescription}");
        Console.WriteLine($"GC      : {(GCSettings.IsServerGC ? "server" : "workstation")}, latency={GCSettings.LatencyMode}, LOH threshold=85,000 B");
        Console.WriteLine($"Mode    : {(quick ? "quick" : "full")}; numbers are one run after warmup, not a benchmark suite.");
        Console.WriteLine();

        int objectCount = quick ? 2_000 : 5_000;
        int frames = quick ? 600 : 1_800;
        int spawnPerFrame = quick ? 500 : 1_000;
        int spawnFrames = quick ? 200 : 600;
        int pickQueries = quick ? 500 : 2_000;
        int serializationSaves = quick ? 5 : 20;
        int renderFrames = quick ? 300 : 900;

        World optimizedWorld = BuildOptimizedWorld(objectCount);
        NaiveWorld naiveWorld = BuildNaiveWorld(objectCount);

        var rows = new List<Measurement>();

        rows.Add(Measure(
            $"Tick {optimizedWorld.Objects.Length} x {frames}",
            "naive class/LINQ",
            frames,
            () =>
            {
                for (int i = 0; i < frames; i++) naiveWorld.Tick(Dt);
                _sink += (long)SumNaive(naiveWorld);
            },
            warmup: true));

        rows.Add(Measure(
            $"Tick {optimizedWorld.Objects.Length} x {frames}",
            "cached structs",
            frames,
            () =>
            {
                for (int i = 0; i < frames; i++) optimizedWorld.Tick(Dt);
                _sink += (long)SumOptimized(optimizedWorld);
            },
            warmup: !quick));

        var template = new SpawnTemplate("spin-shape", () =>
        {
            var gameObject = new GameObject(0, "pooled");
            gameObject.Add(new SpinComponent());
            gameObject.Add(new ShapeComponent());
            return gameObject;
        });
        var pool = new ScenePool(template, 2_048);
        var rented = new GameObject[spawnPerFrame];
        long spawnOperations = (long)spawnFrames * spawnPerFrame;

        rows.Add(Measure(
            $"Spawn/despawn {spawnPerFrame}/frame x {spawnFrames}",
            "ScenePool",
            spawnOperations,
            () =>
            {
                for (int frame = 0; frame < spawnFrames; frame++)
                {
                    for (int i = 0; i < spawnPerFrame; i++) rented[i] = pool.Rent();
                    for (int i = 0; i < spawnPerFrame; i++) pool.Return(rented[i]);
                }
                _sink += rented.Length;
            },
            warmup: true));

        rows.Add(Measure(
            $"Spawn/despawn {spawnPerFrame}/frame x {spawnFrames}",
            "new/GC",
            spawnOperations,
            () =>
            {
                var live = new List<NaiveObject>(spawnPerFrame);
                for (int frame = 0; frame < spawnFrames; frame++)
                {
                    live.Clear();
                    for (int i = 0; i < spawnPerFrame; i++)
                    {
                        var gameObject = new NaiveObject(i, "naive");
                        gameObject.Components.Add(new NaiveSpin { GameObject = gameObject });
                        gameObject.Components.Add(new NaiveShape { GameObject = gameObject });
                        live.Add(gameObject);
                    }
                }
                _sink += live.Count;
            },
            warmup: true));

        Aabb[] aabbs = BuildAabbs(optimizedWorld);
        var queryX = new float[pickQueries];
        var queryY = new float[pickQueries];
        var random = new Random(42);
        for (int i = 0; i < pickQueries; i++)
        {
            queryX[i] = (float)(random.NextDouble() * 40.0 - 20.0);
            queryY[i] = (float)(random.NextDouble() * 40.0 - 20.0);
        }

        rows.Add(Measure(
            $"Pick {pickQueries} x {aabbs.Length}",
            "struct AABB",
            pickQueries,
            () =>
            {
                int hits = 0;
                for (int query = 0; query < pickQueries; query++)
                {
                    float x = queryX[query];
                    float y = queryY[query];
                    for (int i = 0; i < aabbs.Length; i++)
                    {
                        if (aabbs[i].Contains(x, y)) hits++;
                    }
                }
                _sink += hits;
            },
            warmup: true));

        var naiveObjects = naiveWorld.Objects;
        rows.Add(Measure(
            $"Pick {pickQueries} x {naiveObjects.Count}",
            "LINQ",
            pickQueries,
            () =>
            {
                int hits = 0;
                for (int query = 0; query < pickQueries; query++)
                {
                    float x = queryX[query];
                    float y = queryY[query];
                    hits += naiveObjects
                        .Where(gameObject =>
                        {
                            NaiveVec2 position = gameObject.Transform.WorldPosition;
                            return MathF.Abs(position.X - x) < 0.5f && MathF.Abs(position.Y - y) < 0.5f;
                        })
                        .ToList()
                        .Count;
                }
                _sink += hits;
            },
            warmup: true));

        int pooledBytes;
        using (var serializer = new SerializationBufferPool())
        {
            rows.Add(Measure(
                $"Serialize {optimizedWorld.Objects.Length} x {serializationSaves}",
                "Utf8Json pooled",
                serializationSaves,
                () =>
                {
                    int total = 0;
                    for (int save = 0; save < serializationSaves; save++) total += serializer.Serialize(optimizedWorld);
                    _sink += total;
                },
                warmup: true));
            pooledBytes = serializer.Serialize(optimizedWorld);
        }

        int naiveBytes = 0;
        rows.Add(Measure(
            $"Serialize {optimizedWorld.Objects.Length} x {serializationSaves}",
            "JsonSerializer DTO",
            serializationSaves,
            () =>
            {
                int total = 0;
                int lastBytes = 0;
                ReadOnlySpan<GameObject> objects = optimizedWorld.Objects;
                for (int save = 0; save < serializationSaves; save++)
                {
                    var dtos = new List<ObjectDto>(objects.Length);
                    for (int i = 0; i < objects.Length; i++)
                    {
                        GameObject gameObject = objects[i];
                        dtos.Add(new ObjectDto(
                            gameObject.Id,
                            gameObject.Name,
                            gameObject.Transform.Position.X,
                            gameObject.Transform.Position.Y));
                    }
                    lastBytes = JsonSerializer.Serialize(dtos).Length;
                    total += lastBytes;
                }
                naiveBytes = lastBytes;
                _sink += total;
            },
            warmup: true));

        var renderPool = new RenderBufferPool(8_192);
        rows.Add(Measure(
            $"Render {optimizedWorld.Objects.Length} x {renderFrames}",
            "pooled buffer",
            renderFrames,
            () =>
            {
                ReadOnlySpan<GameObject> objects = optimizedWorld.Objects;
                for (int frame = 0; frame < renderFrames; frame++)
                {
                    renderPool.BeginFrame();
                    for (int i = 0; i < objects.Length; i++)
                    {
                        GameObject gameObject = objects[i];
                        renderPool.Add(new DrawCommand
                        {
                            ObjectId = gameObject.Id,
                            Matrix = gameObject.Transform.WorldMatrix,
                            Size = Vec2.One,
                        });
                    }
                    _sink += renderPool.Count;
                }
            },
            warmup: true));

        rows.Add(Measure(
            $"Render {optimizedWorld.Objects.Length} x {renderFrames}",
            "new List/frame",
            renderFrames,
            () =>
            {
                ReadOnlySpan<GameObject> objects = optimizedWorld.Objects;
                for (int frame = 0; frame < renderFrames; frame++)
                {
                    var commands = new List<DrawCommand>(objects.Length);
                    for (int i = 0; i < objects.Length; i++)
                    {
                        GameObject gameObject = objects[i];
                        commands.Add(new DrawCommand
                        {
                            ObjectId = gameObject.Id,
                            Matrix = gameObject.Transform.WorldMatrix,
                            Size = Vec2.One,
                        });
                    }
                    _sink += commands.Count;
                }
            },
            warmup: true));

        long idleIterations = quick ? 100_000 : 1_000_000;
        rows.Add(Measure(
            "Idle loop",
            "baseline",
            idleIterations,
            () =>
            {
                long sum = 0;
                for (long i = 0; i < idleIterations; i++) sum += i;
                _sink += sum;
            },
            warmup: false));

        PrintTable(rows);
        Console.WriteLine();
        Console.WriteLine($"ScenePool: rents={pool.Rents:N0}, returns={pool.Returns:N0}, hits={pool.Hits:N0}, misses={pool.Misses:N0}, retained={pool.Retained:N0}");
        Console.WriteLine($"Serialized bytes: pooled={pooledBytes:N0}, JsonSerializer={naiveBytes:N0}");
        Console.WriteLine($"Checksum sink: {_sink}");
        return 0;
    }

    private static Measurement Measure(string scenario, string mode, long ops, Action action, bool warmup)
    {
        if (warmup) action();

        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect();

        int gen0 = GC.CollectionCount(0);
        int gen1 = GC.CollectionCount(1);
        int gen2 = GC.CollectionCount(2);
        TimeSpan pauseBefore = GC.GetTotalPauseDuration();
        // Capture the working set before taking the allocation baseline: the
        // Process lookup itself allocates and must not be charged to the test.
        long workingSetBefore = Process.GetCurrentProcess().WorkingSet64;
        long allocatedBefore = GC.GetAllocatedBytesForCurrentThread();

        long startTimestamp = Stopwatch.GetTimestamp();
        action();
        double elapsedMilliseconds = (Stopwatch.GetTimestamp() - startTimestamp) * 1000.0 / Stopwatch.Frequency;

        long allocatedAfter = GC.GetAllocatedBytesForCurrentThread();
        TimeSpan pauseAfter = GC.GetTotalPauseDuration();
        long workingSetAfter = Process.GetCurrentProcess().WorkingSet64;

        return new Measurement(
            scenario,
            mode,
            ops,
            elapsedMilliseconds,
            allocatedAfter - allocatedBefore,
            GC.CollectionCount(0) - gen0,
            GC.CollectionCount(1) - gen1,
            GC.CollectionCount(2) - gen2,
            (pauseAfter - pauseBefore).TotalMilliseconds,
            Math.Max(workingSetBefore, workingSetAfter));
    }

    private static void PrintTable(List<Measurement> rows)
    {
        Console.WriteLine(
            $"{"Scenario",-40} {"Mode",-20} {"ms",10} {"alloc KB",12} {"B/op",10} {"Gen0",5} {"Gen1",5} {"Gen2",5} {"pause ms",10} {"WS MB",7}");
        Console.WriteLine(new string('-', 130));
        foreach (Measurement row in rows)
        {
            Console.WriteLine(
                $"{row.Scenario,-40} {row.Mode,-20} {row.Milliseconds,10:F1} {row.AllocatedBytes / 1024.0,12:F1} {row.BytesPerOp,10:F1} {row.Gen0,5} {row.Gen1,5} {row.Gen2,5} {row.PauseMs,10:F1} {row.WorkingSetMb,7}");
        }
    }

    private static World BuildOptimizedWorld(int objectCount)
    {
        var world = new World();
        int roots = Math.Max(1, objectCount / 50);
        int perRoot = Math.Max(1, objectCount / roots);
        int id = 0;

        for (int rootIndex = 0; rootIndex < roots; rootIndex++)
        {
            var root = new GameObject(id++, $"root-{rootIndex}");
            root.SetPosition(new Vec2((rootIndex % 10) * 2f, (rootIndex / 10) * 2f));
            root.SetRotation(rootIndex * 0.7f);
            root.Add(new SpinComponent());
            root.Add(new ShapeComponent());
            world.AddRoot(root);

            for (int childIndex = 1; childIndex < perRoot; childIndex++)
            {
                var child = new GameObject(id++, $"child-{rootIndex}-{childIndex}");
                child.SetPosition(new Vec2((childIndex % 5) * 0.4f, (childIndex / 5) * 0.4f));
                child.Add(new SpinComponent());
                child.Add(new ShapeComponent());
                child.SetParent(root);
            }
        }

        world.MarkDirty();
        return world;
    }

    private static NaiveWorld BuildNaiveWorld(int objectCount)
    {
        var world = new NaiveWorld();
        int roots = Math.Max(1, objectCount / 50);
        int perRoot = Math.Max(1, objectCount / roots);
        int id = 0;

        for (int rootIndex = 0; rootIndex < roots; rootIndex++)
        {
            var root = new NaiveObject(id++, $"root-{rootIndex}");
            root.Transform.Position.X = (rootIndex % 10) * 2f;
            root.Transform.Position.Y = (rootIndex / 10) * 2f;
            root.Transform.Rotation = rootIndex * 0.7f;
            root.Components.Add(new NaiveSpin { GameObject = root });
            root.Components.Add(new NaiveShape { GameObject = root });
            world.Objects.Add(root);

            for (int childIndex = 1; childIndex < perRoot; childIndex++)
            {
                var child = new NaiveObject(id++, $"child-{rootIndex}-{childIndex}");
                child.Transform.Position.X = (childIndex % 5) * 0.4f;
                child.Transform.Position.Y = (childIndex / 5) * 0.4f;
                child.Components.Add(new NaiveSpin { GameObject = child });
                child.Components.Add(new NaiveShape { GameObject = child });
                child.Parent = root;
                root.Children.Add(child);
                world.Objects.Add(child);
            }
        }

        return world;
    }

    private static double SumOptimized(World world)
    {
        double sum = 0;
        ReadOnlySpan<GameObject> objects = world.Objects;
        for (int i = 0; i < objects.Length; i++)
        {
            List<Component> components = objects[i].Components;
            for (int j = 0; j < components.Count; j++)
            {
                sum += components[j] switch
                {
                    SpinComponent spin => spin.Checksum,
                    ShapeComponent shape => shape.Checksum,
                    _ => 0,
                };
            }
        }
        return sum;
    }

    private static double SumNaive(NaiveWorld world)
    {
        double sum = 0;
        foreach (NaiveObject gameObject in world.Objects)
        {
            foreach (NaiveComponent component in gameObject.Components)
            {
                sum += component switch
                {
                    NaiveSpin spin => spin.Checksum,
                    NaiveShape shape => shape.Checksum,
                    _ => 0,
                };
            }
        }
        return sum;
    }

    private readonly struct Aabb
    {
        private readonly float _minX;
        private readonly float _minY;
        private readonly float _maxX;
        private readonly float _maxY;

        public Aabb(float centerX, float centerY, float halfSize = 0.5f)
        {
            _minX = centerX - halfSize;
            _minY = centerY - halfSize;
            _maxX = centerX + halfSize;
            _maxY = centerY + halfSize;
        }

        public bool Contains(float x, float y) => x >= _minX && x <= _maxX && y >= _minY && y <= _maxY;
    }

    private static Aabb[] BuildAabbs(World world)
    {
        ReadOnlySpan<GameObject> objects = world.Objects;
        var aabbs = new Aabb[objects.Length];
        for (int i = 0; i < objects.Length; i++)
        {
            Vec2 position = objects[i].Transform.WorldPosition;
            aabbs[i] = new Aabb(position.X, position.Y);
        }
        return aabbs;
    }

    private sealed record ObjectDto(int Id, string Name, float X, float Y);
}
