using System.Windows;

namespace EZCatch.Wpf;

public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        UiLanguage.Load();
        base.OnStartup(e);
    }
}
