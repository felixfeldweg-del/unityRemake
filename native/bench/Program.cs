using MvpBench;

string[] arguments = Environment.GetCommandLineArgs();
bool verify = arguments.Contains("--verify");
bool quick = arguments.Contains("--quick");

return verify ? Verification.Run() : Benchmarks.Run(quick);
