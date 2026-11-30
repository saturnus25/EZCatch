using static EZCatch.Wpf.UiLanguage;
using Microsoft.Web.WebView2.Core;
using System.IO;
using System.Text.Json;
using System.Windows;

namespace EZCatch.Wpf;

public partial class ReportWindow : Window
{
    private readonly string htmlPath;
    private readonly string webViewData;
    private readonly string reportUri = $"https://{Guid.NewGuid():N}.ezcatch.invalid/informe.html";
    private readonly Dictionary<string, Finding> authorized;
    private readonly string[] roots;
    private readonly CancellationTokenSource lifetime = new();

    internal ReportWindow(string directory, ReportData report, string webViewData)
    {
        InitializeComponent();
        htmlPath = Path.Combine(directory, "informe.html");
        this.webViewData = webViewData;
        roots = report.Roots;
        authorized = report.Findings.Where(finding => finding.Path is not null)
            .ToDictionary(finding => finding.Id, StringComparer.Ordinal);
    }

    private async void Window_Loaded(object sender, RoutedEventArgs e)
    {
        var cancellation = lifetime.Token;
        try
        {
            if (new FileInfo(htmlPath).Length > 144 * 1024 * 1024)
                throw new InvalidDataException(L("El informe supera el límite de visualización.", "The report exceeds the viewer's size limit."));
            byte[] html = await File.ReadAllBytesAsync(htmlPath, cancellation);
            var environment = await CoreWebView2Environment.CreateAsync(userDataFolder: webViewData,
                options: new CoreWebView2EnvironmentOptions
                {
                    AreBrowserExtensionsEnabled = false,
                    AdditionalBrowserArguments = "--disable-background-networking --disable-component-update --disable-sync --no-first-run"
                });
            cancellation.ThrowIfCancellationRequested();
            await Browser.EnsureCoreWebView2Async(environment);
            cancellation.ThrowIfCancellationRequested();
            var core = Browser.CoreWebView2;
            core.Settings.AreHostObjectsAllowed = false;
            core.Settings.AreDevToolsEnabled = false;
            core.Settings.AreDefaultScriptDialogsEnabled = false;
            core.Settings.AreDefaultContextMenusEnabled = false;
            core.Settings.IsGeneralAutofillEnabled = false;
            core.Settings.IsPasswordAutosaveEnabled = false;
            core.Settings.IsStatusBarEnabled = false;
            core.Settings.IsWebMessageEnabled = true;
            core.NavigationStarting += (_, args) => args.Cancel = args.Uri != reportUri;
            core.FrameNavigationStarting += (_, args) => args.Cancel = true;
            core.NewWindowRequested += (_, args) => args.Handled = true;
            core.DownloadStarting += (_, args) => args.Cancel = true;
            core.PermissionRequested += (_, args) => args.State = CoreWebView2PermissionState.Deny;
            core.AddWebResourceRequestedFilter("*", CoreWebView2WebResourceContext.All, CoreWebView2WebResourceRequestSourceKinds.All);
            core.WebResourceRequested += (_, args) =>
            {
                args.Response = args.Request.Uri == reportUri && args.Request.Method == "GET"
                    ? environment.CreateWebResourceResponse(new MemoryStream(html, writable: false), 200, "OK", "Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store")
                    : environment.CreateWebResourceResponse(null, 403, "Forbidden", "");
            };
            core.WebMessageReceived += WebMessageReceived;
            core.NavigationCompleted += (_, args) =>
            {
                Status.Text = args.IsSuccess ? L("Informe local de EZCatch", "Local EZCatch report") : $"{L("No se pudo cargar el informe", "Could not load the report")} ({args.WebErrorStatus}).";
            };
            core.Navigate(reportUri);
        }
        catch (OperationCanceledException) when (cancellation.IsCancellationRequested) { }
        catch (Exception error)
        {
            if (!cancellation.IsCancellationRequested)
                Status.Text = $"{L("No se pudo abrir el visor local. Puedes exportar el informe HTML desde la ventana principal.", "Could not open the local viewer. Export the HTML report from the main window.")} {error.Message}";
        }
    }

    private void WebMessageReceived(object? sender, CoreWebView2WebMessageReceivedEventArgs args)
    {
        if (!string.Equals(args.Source, reportUri, StringComparison.Ordinal)
            || !string.Equals(Browser.CoreWebView2.Source, reportUri, StringComparison.Ordinal))
            return;
        string message = args.WebMessageAsJson;
        if (message.Length > 120)
            return;
        try
        {
            using var json = JsonDocument.Parse(message, new JsonDocumentOptions { MaxDepth = 2 });
            var value = json.RootElement;
            if (value.ValueKind != JsonValueKind.Object || value.EnumerateObject().Count() != 2
                || !value.TryGetProperty("action", out var action) || action.ValueKind != JsonValueKind.String
                || !action.ValueEquals("open-location")
                || !value.TryGetProperty("id", out var id) || id.ValueKind != JsonValueKind.String
                || id.GetString() is not { } key || !authorized.TryGetValue(key, out var finding))
                return;
            ExplorerLocation.Open(finding, roots);
            Status.Text = $"{L("Ubicación abierta en el Explorador", "Location opened in File Explorer")} · {finding.Name}";
        }
        catch (JsonException) { }
        catch (Exception error)
        {
            Status.Text = $"{L("No se pudo abrir la ubicación.", "Could not open the location.")} {error.Message}";
        }
    }

    private void Return_Click(object sender, RoutedEventArgs e) => Close();

    private void Window_Closed(object? sender, EventArgs e)
    {
        lifetime.Cancel();
        Browser.Dispose();
        lifetime.Dispose();
    }
}
