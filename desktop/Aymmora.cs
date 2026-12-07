using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shell;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.Wpf;

internal sealed class Aymmora : Window
{
    private static readonly ImageSource PreviousIcon = Glyph("M2,4 H4 V12 H2 Z M13,3 V13 L5,8 Z");
    private static readonly ImageSource PlayIcon = Glyph("M5,3 V13 L13,8 Z");
    private static readonly ImageSource PauseIcon = Glyph("M4,3 H7 V13 H4 Z M9,3 H12 V13 H9 Z");
    private static readonly ImageSource NextIcon = Glyph("M14,4 H12 V12 H14 Z M3,3 V13 L11,8 Z");

    private readonly Uri appUrl;
    private readonly WebView2 web = new WebView2();
    private readonly JavaScriptSerializer json = new JavaScriptSerializer { MaxJsonLength = 256 };
    private readonly ThumbButtonInfo previous;
    private readonly ThumbButtonInfo toggle;
    private readonly ThumbButtonInfo next;

    private Aymmora(Uri appUrl)
    {
        this.appUrl = appUrl;
        Title = "Aymmora — Music Player";
        Width = 1240;
        Height = 820;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        Background = new SolidColorBrush(Color.FromRgb(10, 14, 12));
        web.DefaultBackgroundColor = System.Drawing.Color.FromArgb(10, 14, 12);
        Icon = ReadAppIcon();
        Content = web;

        TaskbarItemInfo = new TaskbarItemInfo();
        previous = MakeButton("previous", "Previous track", PreviousIcon);
        toggle = MakeButton("toggle", "Play", PlayIcon);
        next = MakeButton("next", "Next track", NextIcon);
        Loaded += InitializeWebView;
        Closed += (sender, args) => web.Dispose();
    }

    [STAThread]
    private static void Main(string[] args)
    {
        using (var urlResource = Assembly.GetExecutingAssembly().GetManifestResourceStream("AppUrl"))
        using (var reader = new StreamReader(urlResource))
        {
            var url = args.Length == 1 && args[0] == "--local"
                ? new Uri("http://127.0.0.1:41731/index.html")
                : new Uri(reader.ReadLine());
            new Application().Run(new Aymmora(url));
        }
    }

    private async void InitializeWebView(object sender, RoutedEventArgs args)
    {
        Loaded -= InitializeWebView;
        var profile = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "Aymmora", "WebView2");
        try
        {
            var options = new CoreWebView2EnvironmentOptions("--autoplay-policy=no-user-gesture-required");
            await web.EnsureCoreWebView2Async(await CoreWebView2Environment.CreateAsync(null, profile, options));
        }
        catch (WebView2RuntimeNotFoundException)
        {
            MessageBox.Show(this, "Install Microsoft Edge WebView2 Runtime to open Aymmora.", "Aymmora");
            Close();
            return;
        }
        catch (Exception error)
        {
            if (IsLoaded) MessageBox.Show(this, error.Message, "Aymmora");
            Close();
            return;
        }

        var core = web.CoreWebView2;
        core.Settings.AreHostObjectsAllowed = false;
        core.NavigationStarting += (view, navigation) =>
        {
            navigation.Cancel = !IsAppOrigin(navigation.Uri);
            if (navigation.Cancel)
            {
                if (navigation.IsUserInitiated) OpenExternal(navigation.Uri);
                return;
            }
            previous.IsEnabled = toggle.IsEnabled = next.IsEnabled = false;
        };
        core.NewWindowRequested += (view, popup) =>
        {
            popup.Handled = true;
            if (popup.IsUserInitiated) OpenExternal(popup.Uri);
        };
        core.WebMessageReceived += ReceiveTransportState;
        web.Source = appUrl;
    }

    private ThumbButtonInfo MakeButton(string action, string label, ImageSource icon)
    {
        var button = new ThumbButtonInfo { Description = label, ImageSource = icon, IsEnabled = false };
        button.Click += (sender, args) =>
        {
            var core = web.CoreWebView2;
            if (core != null && IsAppOrigin(core.Source)) core.PostWebMessageAsString(action);
        };
        TaskbarItemInfo.ThumbButtonInfos.Add(button);
        return button;
    }

    private void ReceiveTransportState(object sender, CoreWebView2WebMessageReceivedEventArgs args)
    {
        if (!IsAppOrigin(args.Source)) return;
        TransportState state;
        try { state = json.Deserialize<TransportState>(args.WebMessageAsJson); }
        catch (ArgumentException) { return; }
        catch (InvalidOperationException) { return; }
        if (state == null) return;

        previous.IsEnabled = state.previous;
        toggle.IsEnabled = state.toggle;
        next.IsEnabled = state.next;
        toggle.Description = state.playing ? "Pause" : "Play";
        toggle.ImageSource = state.playing ? PauseIcon : PlayIcon;
    }

    private bool IsAppOrigin(string url)
    {
        Uri target;
        return Uri.TryCreate(url, UriKind.Absolute, out target)
            && Uri.Compare(appUrl, target, UriComponents.SchemeAndServer, UriFormat.SafeUnescaped,
                StringComparison.OrdinalIgnoreCase) == 0;
    }

    private static void OpenExternal(string url)
    {
        Uri target;
        if (Uri.TryCreate(url, UriKind.Absolute, out target)
            && (target.Scheme == Uri.UriSchemeHttps || target.Scheme == Uri.UriSchemeHttp))
            Process.Start(new ProcessStartInfo(target.AbsoluteUri) { UseShellExecute = true });
    }

    private static ImageSource Glyph(string path)
    {
        // The dark outline keeps the glyph legible on both light and dark taskbars.
        return new DrawingImage(new GeometryDrawing(Brushes.White,
            new Pen(Brushes.DimGray, 0.9), Geometry.Parse(path)));
    }

    private static ImageSource ReadAppIcon()
    {
        using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("AppIcon"))
            return BitmapFrame.Create(stream, BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
    }

    public sealed class TransportState
    {
        public bool previous { get; set; }
        public bool toggle { get; set; }
        public bool next { get; set; }
        public bool playing { get; set; }
    }
}
