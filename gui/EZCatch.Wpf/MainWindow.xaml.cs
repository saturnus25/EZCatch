using System.ComponentModel;
using System.Globalization;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace EZCatch.Wpf;

public partial class MainWindow : Window
{
    private readonly CancellationTokenSource lifetime = new();
    private readonly EngineClient engine = new();
    private bool closing;
    private bool closed;
    private bool compact;

    public MainWindow()
    {
        InitializeComponent();
        AppVersion.Text = "Versión " + Assembly.GetExecutingAssembly().GetName().Version?.ToString(3);
        Profile_Changed(this, null);
    }

    private void Window_Loaded(object sender, RoutedEventArgs e) => startup = InitializeAsync();

    private void Workspace_SizeChanged(object sender, SizeChangedEventArgs e) => ApplyLayout(e.NewSize.Width);

    private void ApplyLayout(double width)
    {
        if (InspectorPanel is null || width <= 0)
            return;
        bool useCompact = width < 970;
        if (compact != useCompact)
        {
            compact = useCompact;
            SetupColumn.Width = new GridLength(compact ? 0 : 256);
            PaneGap.Width = new GridLength(compact ? 0 : 14);
            Grid.SetColumnSpan(SetupPanel, compact ? 3 : 1);
            Grid.SetColumnSpan(ResultsPanel, compact ? 3 : 1);
            Grid.SetColumn(ResultsPanel, compact ? 0 : 2);
            CompactNavigation.Visibility = compact ? Visibility.Visible : Visibility.Collapsed;
            if (compact && scanCancellation is not null)
                CompactSetup.IsChecked = true;
            else if (compact && report is not null)
                CompactResults.IsChecked = true;
            UpdateCompactView();
        }

        splitReview = width >= 1230;
        InspectorColumn.Width = new GridLength(splitReview ? 310 : 0);
        InspectorGap.Width = new GridLength(splitReview ? 12 : 0);
        Grid.SetColumn(InspectorPanel, splitReview ? 2 : 0);
        ApplyReviewView();
    }

    private void ApplyReviewView()
    {
        if (InspectorBackButton is null || WarningsPanel is null)
            return;
        bool showInspector = splitReview || reviewView != ReviewView.List;
        bool showWarnings = reviewView == ReviewView.Warnings;
        bool showInstances = reviewView == ReviewView.Instances;
        bool showEvidence = !showWarnings && !showInstances;
        bool hasFinding = FindingsGrid.SelectedItem is Finding;
        ResultsList.Visibility = splitReview || !showInspector ? Visibility.Visible : Visibility.Collapsed;
        InspectorPanel.Visibility = showInspector ? Visibility.Visible : Visibility.Collapsed;
        InspectorBackButton.Visibility = !splitReview || !showEvidence ? Visibility.Visible : Visibility.Collapsed;
        WarningsPanel.Visibility = showWarnings ? Visibility.Visible : Visibility.Collapsed;
        InstancesPanel.Visibility = showInstances ? Visibility.Visible : Visibility.Collapsed;
        FindingDetails.Visibility = showEvidence && hasFinding ? Visibility.Visible : Visibility.Collapsed;
        InspectorEmpty.Visibility = showEvidence && !hasFinding ? Visibility.Visible : Visibility.Collapsed;
        InspectorTitle.Text = showWarnings ? "Avisos del análisis" : showInstances ? "Instancias de Minecraft" : "Evidencias";
    }

    private void CompactView_Changed(object sender, RoutedEventArgs e) => UpdateCompactView();

    private void UpdateCompactView()
    {
        if (SetupPanel is null || ResultsPanel is null)
            return;
        bool showResults = CompactResults.IsChecked == true;
        SetupPanel.Visibility = !compact || !showResults ? Visibility.Visible : Visibility.Collapsed;
        ResultsPanel.Visibility = !compact || showResults ? Visibility.Visible : Visibility.Collapsed;
    }

    private void Window_PreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Escape && reviewView != ReviewView.List && ResultsPanel.IsVisible
            && !ConfidencePicker.IsDropDownOpen && !MethodPicker.IsDropDownOpen)
        {
            e.Handled = true;
            ReturnToFindings();
            return;
        }
        if (e.IsRepeat || Keyboard.Modifiers != ModifierKeys.Control)
            return;
        switch (e.Key)
        {
            case Key.F:
                e.Handled = true;
                if (compact)
                    CompactResults.IsChecked = true;
                reviewView = ReviewView.List;
                ApplyReviewView();
                SearchBox.Focus();
                SearchBox.SelectAll();
                break;
            case Key.Enter when ScanButton.IsEnabled:
                e.Handled = true;
                if (compact)
                    CompactSetup.IsChecked = true;
                Scan_Click(this, e);
                break;
            case Key.E when ExportButton.IsEnabled:
                e.Handled = true;
                Export_Click(this, e);
                break;
        }
    }

    private static string FormatCount(int count) => count.ToString("N0", CultureInfo.GetCultureInfo("es-ES"));

    private static string SelectedTag(ComboBox combo) => (combo.SelectedItem as ComboBoxItem)?.Tag as string ?? "";

    private void UpdateControls()
    {
        bool idle = !closing && scanCancellation is null;
        ScanButton.IsEnabled = ready && idle && !exportBusy;
        CancelButton.IsEnabled = !closing && scanCancellation is { IsCancellationRequested: false };
        ProfilePicker.IsEnabled = ThreadsPicker.IsEnabled = ChooseButton.IsEnabled = idle;
        ActiveInstances.IsEnabled = idle && (selectedRoot is null || DiscoverRoots.IsChecked == true);
        ReadClassLogs.IsEnabled = ActiveInstances.IsEnabled && ActiveInstances.IsChecked == true;
        InspectJvm.IsEnabled = ReadClassLogs.IsEnabled;
        ClearButton.IsEnabled = DiscoverRoots.IsEnabled = idle && selectedRoot is not null;
        ClearButton.Visibility = DiscoverRoots.Visibility = selectedRoot is null ? Visibility.Collapsed : Visibility.Visible;
        CancelButton.Visibility = ScanProgress.Visibility = scanCancellation is null ? Visibility.Collapsed : Visibility.Visible;
        bool dictionaryIdle = ready && idle && !dictionaryBusy;
        RefreshButton.IsEnabled = ImportButton.IsEnabled = DefaultButton.IsEnabled = dictionaryIdle;
        ReportButton.IsEnabled = !closing && reportPath is not null;
        ExportButton.IsEnabled = ReportButton.IsEnabled && !exportBusy;
    }

    private async void Window_Closing(object? sender, CancelEventArgs e)
    {
        if (closed)
            return;
        e.Cancel = true;
        if (closing)
            return;
        if (exportBusy)
        {
            SetScanState("La exportación está en curso. Puedes cerrar al terminar.", "active");
            return;
        }
        if (reportPath is not null && !reportExported)
        {
            string message = scanCancellation is null
                ? "El informe de esta sesión todavía no se ha exportado."
                : "Se detendrá el análisis en curso y se descartará el informe temporal sin exportar.";
            if (!ConfirmDiscard(message, "¿Cerrar EZCatch?"))
                return;
        }
        else if (scanCancellation is not null && !ConfirmDiscard(
            "Todavía hay un análisis en curso. Al cerrar se detendrá.", "¿Cerrar EZCatch?"))
        {
            return;
        }
        closing = true;
        UpdateControls();
        lifetime.Cancel();
        foreach (Window child in OwnedWindows.Cast<Window>().ToArray())
            child.Close();
        await Task.Yield();
        await Task.WhenAll(startup, dictionaryWork, scan, export);
        engine.Dispose();
        lifetime.Dispose();
        closed = true;
        Close();
    }
}
