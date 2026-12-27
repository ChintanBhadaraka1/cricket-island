// Cricket Island.exe: starts the island with no console window.
// The first time on a PC it also downloads what the app needs, showing a small progress window.
// Build: npm run launcher   (uses the C# compiler that is part of Windows)
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("Cricket Island")]
[assembly: AssemblyProduct("Cricket Island")]
[assembly: AssemblyDescription("Live cricket score island")]
[assembly: AssemblyVersion("1.1.0.0")]

static class Launcher
{
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
    static readonly string Runtime = Path.Combine(Root, @"node_modules\electron\dist\electron.exe");
    static readonly string Installer = Path.Combine(Root, @"node_modules\electron\install.js");

    [STAThread]
    static void Main()
    {
        if (!File.Exists(Path.Combine(Root, "package.json")))
        {
            MessageBox.Show("Keep \"Cricket Island.exe\" inside its folder, next to package.json. To start it from somewhere else, make a shortcut to it.", "Cricket Island", MessageBoxButtons.OK, MessageBoxIcon.Information);
            return;
        }
        if (!File.Exists(Runtime))
        {
            Application.EnableVisualStyles();
            using (var f = new SetupWindow(Setup)) { Application.Run(f); if (!f.Ok) return; }
        }
        CloseOutdated();
        try { Process.Start(Hidden(Runtime, "\"" + Root + "\"")); }
        catch (Exception e) { MessageBox.Show("Cricket Island couldn't start.\n\n" + e.Message, "Cricket Island", MessageBoxButtons.OK, MessageBoxIcon.Error); }
    }

    // After an update, a copy that is still running has the old code. Close it so that opening the icon starts the new one.
    static void CloseOutdated()
    {
        DateTime newest = File.GetLastWriteTime(Path.Combine(Root, "package.json"));
        foreach (var f in Directory.GetFiles(Path.Combine(Root, "src"))) { var t = File.GetLastWriteTime(f); if (t > newest) newest = t; }
        foreach (var p in Process.GetProcessesByName("electron"))
        {
            try
            {
                if (string.Equals(p.MainModule.FileName, Runtime, StringComparison.OrdinalIgnoreCase) && p.StartTime < newest) { p.Kill(); p.WaitForExit(3000); }
            }
            catch { } // already closed, or not ours to look at
        }
    }

    static ProcessStartInfo Hidden(string file, string args)
    {
        var p = new ProcessStartInfo(file, args) { WorkingDirectory = Root, UseShellExecute = false, CreateNoWindow = true };
        p.EnvironmentVariables.Remove("ELECTRON_RUN_AS_NODE");
        return p;
    }

    // Returns null when everything is ready, or a message to show.
    static string Setup(Action<string> say)
    {
        string log;
        if (!Run("node", "--version", out log)) return "Node.js is needed once for setup. Install the LTS version from nodejs.org, then open Cricket Island again.";
        if (!File.Exists(Installer))
        {
            say("Downloading the app parts");
            if (!Run("cmd.exe", "/d /c npm install --no-audit --no-fund", out log)) return Failed(log);
        }
        if (!File.Exists(Runtime))
        {
            say("Downloading the app runtime (about 100 MB)");
            if (!Run("node", "\"" + Installer + "\"", out log)) return Failed(log);
        }
        return File.Exists(Runtime) ? null : Failed(log);
    }
    static string Failed(string log)
    {
        string file = Path.Combine(Path.GetTempPath(), "cricket-island-setup.log");
        try { File.WriteAllText(file, log); } catch { }
        return "Setup didn't finish. Check your internet connection and open Cricket Island again.\nDetails: " + file;
    }
    static bool Run(string file, string args, out string log)
    {
        var text = new StringBuilder();
        try
        {
            var info = Hidden(file, args);
            info.RedirectStandardOutput = info.RedirectStandardError = true;
            using (var p = new Process { StartInfo = info })
            {
                DataReceivedEventHandler add = (s, e) => { if (e.Data != null) lock (text) text.AppendLine(e.Data); };
                p.OutputDataReceived += add; p.ErrorDataReceived += add;
                p.Start(); p.BeginOutputReadLine(); p.BeginErrorReadLine(); p.WaitForExit();
                log = text.ToString();
                return p.ExitCode == 0;
            }
        }
        catch (Exception e) { log = text + e.Message; return false; }
    }
}

class SetupWindow : Form
{
    public bool Ok;
    readonly Label line; readonly Button close; readonly System.Windows.Forms.Timer tick; int step;

    public SetupWindow(Func<Action<string>, string> work)
    {
        AutoScaleMode = AutoScaleMode.Dpi; Font = new Font("Segoe UI", 9.75f);
        FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.CenterScreen; Text = "Cricket Island";
        ClientSize = new Size(400, 170); BackColor = Color.FromArgb(28, 30, 42); ForeColor = Color.White; DoubleBuffered = true;
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        var title = new Label { Text = "Setting up Cricket Island", Font = new Font("Segoe UI Semibold", 13f), Location = new Point(24, 22), AutoSize = true, BackColor = Color.Transparent };
        line = new Label { Text = "This happens only once", ForeColor = Color.FromArgb(190, 195, 210), Location = new Point(25, 54), Size = new Size(350, 62), BackColor = Color.Transparent };
        close = new Button { Text = "Close", FlatStyle = FlatStyle.Flat, Location = new Point(290, 122), Size = new Size(86, 30), Visible = false };
        close.FlatAppearance.BorderColor = Color.FromArgb(90, 96, 120); close.Click += (s, e) => Close();
        Controls.AddRange(new Control[] { title, line, close });
        tick = new System.Windows.Forms.Timer { Interval = 260 }; tick.Tick += (s, e) => { step = (step + 1) % 8; Invalidate(); }; tick.Start();
        Shown += (s, e) => new Thread(() =>
        {
            string error = work(t => BeginInvoke((Action)(() => line.Text = t + ". This happens only once.")));
            BeginInvoke((Action)(() =>
            {
                tick.Stop();
                if (error == null) { Ok = true; Close(); return; }
                title.Text = "Setup needs attention"; line.Text = error; close.Visible = true; step = -1; Invalidate();
            }));
        }) { IsBackground = true }.Start();
    }
    protected override void OnResize(EventArgs e)
    {
        base.OnResize(e);
        using (var p = new GraphicsPath()) { int r = 36; p.AddArc(0, 0, r, r, 180, 90); p.AddArc(Width - r, 0, r, r, 270, 90); p.AddArc(Width - r, Height - r, r, r, 0, 90); p.AddArc(0, Height - r, r, r, 90, 90); p.CloseFigure(); Region = new Region(p); }
    }
    // An over's worth of balls fills up while we wait.
    protected override void OnPaint(PaintEventArgs e)
    {
        if (step < 0) return;
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        float k = Width / 400f;
        for (int i = 0; i < 6; i++) using (var b = new SolidBrush(i < step ? Color.FromArgb(222, 52, 62) : Color.FromArgb(62, 66, 86))) e.Graphics.FillEllipse(b, (26 + i * 26) * k, 128 * k, 15 * k, 15 * k);
    }
}
