using static EZCatch.Wpf.UiLanguage;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Text;
using System.Text.Json;

namespace EZCatch.Wpf;

internal sealed class EngineClient : IDisposable
{
    private const int ProtocolVersion = 1;
    private readonly DirectoryInfo session = Directory.CreateTempSubdirectory("EZCatch-");
    private readonly string portable = AppContext.BaseDirectory;
    private readonly string data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "EZCatch");
    private string EnginePath => Path.Combine(session.FullName, "EZC.exe");

    public string NewReportPath() => Path.Combine(session.FullName, "report-" + Guid.NewGuid().ToString("N"));
    public string WebViewData => Path.Combine(session.FullName, "webview");

    public async Task InitializeAsync(CancellationToken cancellation)
    {
        await using var embedded = Assembly.GetExecutingAssembly().GetManifestResourceStream("EZCatch.Engine.exe")
            ?? throw new InvalidOperationException(L("El motor Rust no está en la aplicación.", "The Rust engine is missing from the application."));
        await using var executable = new FileStream(EnginePath, FileMode.CreateNew, FileAccess.Write, FileShare.None, 65536, true);
        await embedded.CopyToAsync(executable, cancellation);
    }

    public async Task RunAsync(IEnumerable<string> arguments, Action<string, JsonElement> receive,
        CancellationToken lifetime, CancellationToken scanCancellation = default)
    {
        bool cancellable = scanCancellation.CanBeCanceled;
        var info = new ProcessStartInfo(EnginePath)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = cancellable,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8
        };
        foreach (string argument in new[] { "--portable-dir", portable, "--data-dir", data }.Concat(arguments))
            info.ArgumentList.Add(argument);

        using var process = Process.Start(info) ?? throw new InvalidOperationException(L("No se pudo iniciar el motor.", "Could not start the engine."));
        Task<string> stderr = process.StandardError.ReadToEndAsync(lifetime);
        using var cancel = scanCancellation.Register(() => SignalCancel(process));
        string? error = null;
        try
        {
            while (await process.StandardOutput.ReadLineAsync(lifetime) is { } line)
            {
                using var message = JsonDocument.Parse(line);
                var packet = message.RootElement;
                if (packet.GetProperty("protocol").GetInt32() != ProtocolVersion)
                    throw new InvalidDataException(L("La interfaz y el motor usan protocolos incompatibles.", "The interface and engine use incompatible protocols."));
                string type = packet.GetProperty("type").GetString() ?? throw new InvalidDataException();
                var payload = packet.GetProperty("data");
                if (type == "error")
                    error = payload.GetProperty("message").GetString();
                else
                    receive(type, payload);
            }
            await process.WaitForExitAsync(lifetime);
            if (process.ExitCode != 0)
                throw new InvalidOperationException(error ?? L($"El motor terminó con error ({process.ExitCode}). ", $"The engine exited with an error ({process.ExitCode}). ") + (await stderr).Trim());
            await stderr;
        }
        finally
        {
            if (!process.HasExited)
            {
                process.Kill();
                await process.WaitForExitAsync();
            }
        }
    }

    private static void SignalCancel(Process process)
    {
        try
        {
            process.StandardInput.WriteLine("cancel");
            process.StandardInput.Flush();
        }
        catch (IOException) { }
        catch (InvalidOperationException) { }
    }

    public void Dispose()
    {
        try { session.Delete(true); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
    }
}
