using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("GoodbyeDPI Pro MAX Kurulum")]
[assembly: AssemblyDescription("GoodbyeDPI Pro MAX Kurulum ve Kaldirma Araci")]
[assembly: AssemblyCompany("GoodbyeDPI Turkey Project")]
[assembly: AssemblyProduct("GoodbyeDPI Pro MAX Setup")]
[assembly: AssemblyCopyright("Copyright © 2026 GoodbyeDPI Turkey")]
[assembly: AssemblyVersion("0.6.5")]
[assembly: AssemblyFileVersion("0.6.5")]

namespace GoodbyeDPISetup
{
    internal static class NativeShellLink
    {
        [ComImport]
        [Guid("00021401-0000-0000-C000-000000000046")]
        private class ShellLink
        {
        }

        [ComImport]
        [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        [Guid("000214F9-0000-0000-C000-000000000046")]
        private interface IShellLinkW
        {
            void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszFile, int cchMaxPath, IntPtr pfd, int fFlags);
            void GetIDList(out IntPtr ppidl);
            void SetIDList(IntPtr pidl);
            void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszName, int cchMaxName);
            void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string pszName);
            void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszDir, int cchMaxPath);
            void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string pszDir);
            void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszArgs, int cchMaxPath);
            void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string pszArgs);
            void GetHotkey(out short pwHotkey);
            void SetHotkey(short wHotkey);
            void GetShowCmd(out int piShowCmd);
            void SetShowCmd(int iShowCmd);
            void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszIconPath, int cchIconPath, out int piIcon);
            void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string pszIconPath, int iIcon);
            void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string pszPathRel, int dwReserved);
            void Resolve(IntPtr hwnd, int fFlags);
            void SetPath([MarshalAs(UnmanagedType.LPWStr)] string pszFile);
        }

        public static void CreateShortcut(string lnkPath, string targetExe, string workDir, string description, string iconPath)
        {
            string parent = Path.GetDirectoryName(lnkPath);
            if (!string.IsNullOrEmpty(parent) && !Directory.Exists(parent))
            {
                Directory.CreateDirectory(parent);
            }

            IShellLinkW link = (IShellLinkW)new ShellLink();
            try
            {
                link.SetPath(targetExe);
                link.SetWorkingDirectory(workDir);
                link.SetDescription(description);
                if (!string.IsNullOrEmpty(iconPath) && File.Exists(iconPath))
                {
                    link.SetIconLocation(iconPath, 0);
                }
                IPersistFile file = (IPersistFile)link;
                file.Save(lnkPath, false);
            }
            finally
            {
                Marshal.FinalReleaseComObject(link);
            }
        }
    }

    internal static class Program
    {
        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        internal static extern bool MoveFileEx(string lpExistingFileName, string lpNewFileName, int dwFlags);

        [STAThread]
        private static void Main(string[] args)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);

            bool isUninstall = false;
            string uninstallTargetDir = null;

            for (int i = 0; i < args.Length; i++)
            {
                string a = args[i] ?? "";
                if (string.Equals(a, "--uninstall", StringComparison.OrdinalIgnoreCase))
                {
                    isUninstall = true;
                }
                else if (string.Equals(a, "--uninstall-temp", StringComparison.OrdinalIgnoreCase) && i + 1 < args.Length)
                {
                    isUninstall = true;
                    uninstallTargetDir = args[++i];
                }
            }

            if (isUninstall && string.IsNullOrEmpty(uninstallTargetDir))
            {
                string currentExe = Application.ExecutablePath;
                string currentDir = Path.GetDirectoryName(currentExe);
                string tempExe = Path.Combine(Path.GetTempPath(), "GoodbyeDPI_ProMAX_Uninstaller.exe");
                try
                {
                    File.Copy(currentExe, tempExe, true);
                    ProcessStartInfo psi = new ProcessStartInfo();
                    psi.FileName = tempExe;
                    psi.Arguments = "--uninstall-temp \"" + currentDir + "\"";
                    psi.UseShellExecute = true;
                    Process.Start(psi);
                    return;
                }
                catch
                {
                    uninstallTargetDir = currentDir;
                }
            }

            using (SetupForm form = new SetupForm(isUninstall, uninstallTargetDir))
            {
                Application.Run(form);
            }
        }
    }

    public sealed class SetupForm : Form
    {
        private const int CS_DROPSHADOW = 0x00020000;
        private const string UninstallRegPath = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\GoodbyeDPIProMAX";

        [DllImport("dwmapi.dll")]
        private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

        private readonly bool _isUninstallMode;
        private readonly string _uninstallDir;
        private string _installDir;
        private bool _createDesktopShortcut = true;
        private bool _createStartMenuShortcut = true;
        private bool _launchAfterInstall = true;

        private bool _isBusy = false;
        private bool _isDone = false;
        private bool _hasError = false;
        private int _progressPct = 0;
        private string _statusText = "";

        private bool _isDragging = false;
        private Point _dragStartPoint;
        private bool _closeHovered = false;
        private bool _browseHovered = false;
        private bool _actionHovered = false;
        private int _hoveredCheck = -1;

        private readonly Rectangle _closeRect = new Rectangle(400, 12, 28, 28);
        private readonly Rectangle _pathBoxRect = new Rectangle(24, 96, 296, 36);
        private readonly Rectangle _browseRect = new Rectangle(328, 96, 88, 36);
        private readonly Rectangle _chkDesktopRect = new Rectangle(24, 150, 392, 26);
        private readonly Rectangle _chkStartMenuRect = new Rectangle(24, 182, 392, 26);
        private readonly Rectangle _chkLaunchRect = new Rectangle(24, 214, 392, 26);
        private readonly Rectangle _progressRect = new Rectangle(24, 266, 392, 10);
        private readonly Rectangle _actionRect = new Rectangle(24, 314, 392, 42);

        private readonly Color _bg = Color.FromArgb(11, 9, 16);
        private readonly Color _card = Color.FromArgb(21, 17, 30);
        private readonly Color _cardHover = Color.FromArgb(32, 26, 45);
        private readonly Color _border = Color.FromArgb(68, 50, 100);
        private readonly Color _accent = Color.FromArgb(124, 58, 237);
        private readonly Color _accentHover = Color.FromArgb(139, 92, 246);
        private readonly Color _emerald = Color.FromArgb(16, 185, 129);
        private readonly Color _rose = Color.FromArgb(244, 63, 94);
        private readonly Color _textPrimary = Color.FromArgb(250, 245, 255);
        private readonly Color _textMuted = Color.FromArgb(178, 161, 199);

        public SetupForm(bool isUninstall, string uninstallDir)
        {
            _isUninstallMode = isUninstall;
            _uninstallDir = !string.IsNullOrEmpty(uninstallDir)
                ? uninstallDir
                : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "GoodbyeDPI Pro MAX");
            _installDir = _uninstallDir;

            this.SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint, true);
            this.UpdateStyles();

            this.Text = isUninstall ? "GoodbyeDPI Pro MAX Kaldir" : "GoodbyeDPI Pro MAX Kurulum";
            this.FormBorderStyle = FormBorderStyle.None;
            this.StartPosition = FormStartPosition.CenterScreen;
            this.ClientSize = new Size(440, 380);
            this.BackColor = _bg;
            this.ForeColor = _textPrimary;
            this.Font = new Font("Segoe UI", 9.5f);
            this.KeyPreview = true;
            try
            {
                this.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
            }
            catch {}

            _statusText = isUninstall
                ? "Uygulama ve WinDivert sürücüsü kaldırılmaya hazır."
                : "Kuruluma hazır";

            this.KeyDown += delegate(object s, KeyEventArgs ke)
            {
                if (ke.KeyCode == Keys.Escape && !_isBusy) this.Close();
            };

            this.MouseDown += delegate(object s, MouseEventArgs me)
            {
                if (me.Button == MouseButtons.Left && me.Y < 60 && !_closeRect.Contains(me.Location))
                {
                    _isDragging = true;
                    _dragStartPoint = me.Location;
                }
            };

            this.MouseMove += delegate(object s, MouseEventArgs me)
            {
                if (_isDragging)
                {
                    this.Location = new Point(
                        this.Location.X + (me.X - _dragStartPoint.X),
                        this.Location.Y + (me.Y - _dragStartPoint.Y));
                    return;
                }

                bool closeH = _closeRect.Contains(me.Location) && !_isBusy;
                bool browseH = !_isUninstallMode && !_isBusy && !_isDone && _browseRect.Contains(me.Location);
                bool actionH = !_isBusy && _actionRect.Contains(me.Location);
                int chkH = -1;
                if (!_isUninstallMode && !_isBusy && !_isDone)
                {
                    if (_chkDesktopRect.Contains(me.Location)) chkH = 0;
                    else if (_chkStartMenuRect.Contains(me.Location)) chkH = 1;
                    else if (_chkLaunchRect.Contains(me.Location)) chkH = 2;
                }

                if (closeH != _closeHovered || browseH != _browseHovered || actionH != _actionHovered || chkH != _hoveredCheck)
                {
                    _closeHovered = closeH;
                    _browseHovered = browseH;
                    _actionHovered = actionH;
                    _hoveredCheck = chkH;
                    this.Invalidate();
                }

                this.Cursor = (closeH || browseH || actionH || chkH >= 0) ? Cursors.Hand : Cursors.Default;
            };

            this.MouseUp += delegate { _isDragging = false; };
            this.MouseLeave += delegate
            {
                if (_closeHovered || _browseHovered || _actionHovered || _hoveredCheck != -1)
                {
                    _closeHovered = false;
                    _browseHovered = false;
                    _actionHovered = false;
                    _hoveredCheck = -1;
                    this.Invalidate();
                }
            };

            this.MouseClick += delegate(object s, MouseEventArgs me)
            {
                if (_isBusy) return;
                if (_closeRect.Contains(me.Location))
                {
                    this.Close();
                    return;
                }
                if (!_isUninstallMode && !_isDone)
                {
                    if (_browseRect.Contains(me.Location))
                    {
                        BrowseFolder();
                        return;
                    }
                    if (_chkDesktopRect.Contains(me.Location)) { _createDesktopShortcut = !_createDesktopShortcut; this.Invalidate(); return; }
                    if (_chkStartMenuRect.Contains(me.Location)) { _createStartMenuShortcut = !_createStartMenuShortcut; this.Invalidate(); return; }
                    if (_chkLaunchRect.Contains(me.Location)) { _launchAfterInstall = !_launchAfterInstall; this.Invalidate(); return; }
                }
                if (_actionRect.Contains(me.Location))
                {
                    if (_isDone)
                    {
                        if (!_isUninstallMode && !_hasError && _launchAfterInstall)
                        {
                            LaunchInstalledApp();
                        }
                        this.Close();
                    }
                    else if (_isUninstallMode)
                    {
                        StartUninstallAsync();
                    }
                    else
                    {
                        StartInstallAsync();
                    }
                }
            };
        }

        protected override CreateParams CreateParams
        {
            get
            {
                CreateParams cp = base.CreateParams;
                cp.ClassStyle |= CS_DROPSHADOW;
                return cp;
            }
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            try
            {
                if (Environment.OSVersion.Platform == PlatformID.Win32NT && Environment.OSVersion.Version.Major >= 10)
                {
                    int dark = 1;
                    DwmSetWindowAttribute(this.Handle, 20, ref dark, sizeof(int));
                    if (Environment.OSVersion.Version.Build >= 22000)
                    {
                        int round = 2;
                        DwmSetWindowAttribute(this.Handle, 33, ref round, sizeof(int));
                    }
                }
            }
            catch {}
        }

        private void BrowseFolder()
        {
            using (FolderBrowserDialog fbd = new FolderBrowserDialog())
            {
                fbd.Description = "GoodbyeDPI Pro MAX kurulum klasörünü seçin:";
                fbd.SelectedPath = _installDir;
                if (fbd.ShowDialog(this) == DialogResult.OK && !string.IsNullOrEmpty(fbd.SelectedPath))
                {
                    string chosen = fbd.SelectedPath.TrimEnd('\\');
                    if (!chosen.EndsWith("GoodbyeDPI Pro MAX", StringComparison.OrdinalIgnoreCase))
                    {
                        chosen = Path.Combine(chosen, "GoodbyeDPI Pro MAX");
                    }
                    _installDir = chosen;
                    this.Invalidate();
                }
            }
        }

        private void LaunchInstalledApp()
        {
            try
            {
                string exePath = Path.Combine(_installDir, "GoodbyeDPI_ProMAX.exe");
                if (File.Exists(exePath))
                {
                    ProcessStartInfo psi = new ProcessStartInfo();
                    psi.FileName = exePath;
                    psi.WorkingDirectory = _installDir;
                    psi.UseShellExecute = true;
                    Process.Start(psi);
                }
            }
            catch {}
        }

        private void PostProgress(int pct, string msg)
        {
            try
            {
                if (!this.IsDisposed && this.IsHandleCreated)
                {
                    this.BeginInvoke((MethodInvoker)delegate
                    {
                        if (this.IsDisposed) return;
                        _progressPct = pct;
                        _statusText = msg;
                        this.Invalidate();
                    });
                }
            }
            catch {}
        }

        private static void StopExistingProcessesAndDriver()
        {
            string[] names = new string[] { "GoodbyeDPI_ProMAX", "goodbyedpi" };
            foreach (string procName in names)
            {
                try
                {
                    Process[] procs = Process.GetProcessesByName(procName);
                    foreach (Process p in procs)
                    {
                        try
                        {
                            if (!p.HasExited)
                            {
                                p.Kill();
                                p.WaitForExit(2500);
                            }
                        }
                        catch {}
                        finally { p.Dispose(); }
                    }
                }
                catch {}
            }

            try
            {
                ProcessStartInfo stopPsi = new ProcessStartInfo("sc.exe", "stop WinDivert");
                stopPsi.CreateNoWindow = true;
                stopPsi.UseShellExecute = false;
                using (Process sp = Process.Start(stopPsi))
                {
                    if (sp != null) sp.WaitForExit(3000);
                }
            }
            catch {}

            try
            {
                ProcessStartInfo delPsi = new ProcessStartInfo("sc.exe", "delete WinDivert");
                delPsi.CreateNoWindow = true;
                delPsi.UseShellExecute = false;
                using (Process dp = Process.Start(delPsi))
                {
                    if (dp != null) dp.WaitForExit(3000);
                }
            }
            catch {}
        }

        private void StartInstallAsync()
        {
            _isBusy = true;
            _hasError = false;
            _progressPct = 5;
            _statusText = "Kurulum hazırlanıyor...";
            this.Invalidate();

            string targetDir = _installDir;
            bool mkDesktop = _createDesktopShortcut;
            bool mkStart = _createStartMenuShortcut;

            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    PostProgress(12, "Çalışan sürümler ve WinDivert kontrol ediliyor...");
                    StopExistingProcessesAndDriver();

                    if (!Directory.Exists(targetDir))
                    {
                        Directory.CreateDirectory(targetDir);
                    }

                    PostProgress(30, "Uygulama dosyaları kuruluyor...");
                    string fullTargetRoot = Path.GetFullPath(targetDir).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
                    Assembly asm = Assembly.GetExecutingAssembly();
                    using (Stream resStream = asm.GetManifestResourceStream("GoodbyeDPI_ProMAX.zip"))
                    {
                        if (resStream == null)
                        {
                            throw new InvalidOperationException("Kurulum paketi kaynağı bulunamadı.");
                        }
                        using (ZipArchive zip = new ZipArchive(resStream, ZipArchiveMode.Read))
                        {
                            int total = Math.Max(1, zip.Entries.Count);
                            int idx = 0;
                            foreach (ZipArchiveEntry entry in zip.Entries)
                            {
                                idx++;
                                if (string.IsNullOrEmpty(entry.Name)) continue;
                                string destPath = Path.GetFullPath(Path.Combine(targetDir, entry.FullName.Replace('/', Path.DirectorySeparatorChar)));
                                if (!destPath.StartsWith(fullTargetRoot, StringComparison.OrdinalIgnoreCase))
                                {
                                    throw new InvalidOperationException("Geçersiz arşiv yolu tespit edildi.");
                                }
                                string destParent = Path.GetDirectoryName(destPath);
                                if (!Directory.Exists(destParent)) Directory.CreateDirectory(destParent);
                                entry.ExtractToFile(destPath, true);

                                int pct = 30 + (int)((idx * 48.0) / total);
                                PostProgress(pct, "Kopyalanıyor: " + entry.Name);
                            }
                        }
                    }

                    PostProgress(82, "Kaldırıcı kaydediliyor...");
                    string installedSetup = Path.Combine(targetDir, "GoodbyeDPI_Setup.exe");
                    if (!string.Equals(Path.GetFullPath(Application.ExecutablePath), Path.GetFullPath(installedSetup), StringComparison.OrdinalIgnoreCase))
                    {
                        File.Copy(Application.ExecutablePath, installedSetup, true);
                    }

                    string exePath = Path.Combine(targetDir, "GoodbyeDPI_ProMAX.exe");
                    string icoPath = Path.Combine(targetDir, "core", "app.ico");
                    if (!File.Exists(icoPath)) icoPath = exePath;

                    PostProgress(90, "Kısayollar oluşturuluyor...");
                    if (mkDesktop)
                    {
                        string deskLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory), "GoodbyeDPI Pro MAX.lnk");
                        NativeShellLink.CreateShortcut(deskLnk, exePath, targetDir, "GoodbyeDPI Pro MAX", icoPath);
                    }
                    if (mkStart)
                    {
                        string startDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu), "Programs", "GoodbyeDPI Pro MAX");
                        NativeShellLink.CreateShortcut(Path.Combine(startDir, "GoodbyeDPI Pro MAX.lnk"), exePath, targetDir, "GoodbyeDPI Pro MAX", icoPath);
                        NativeShellLink.CreateShortcut(Path.Combine(startDir, "GoodbyeDPI Pro MAX Kaldir.lnk"), installedSetup, targetDir, "GoodbyeDPI Pro MAX Kaldir", icoPath);
                    }

                    PostProgress(96, "Windows Program Ekle/Kaldır kaydı yazılıyor...");
                    using (RegistryKey key = Registry.LocalMachine.CreateSubKey(UninstallRegPath))
                    {
                        if (key != null)
                        {
                            key.SetValue("DisplayName", "GoodbyeDPI Pro MAX");
                            key.SetValue("DisplayVersion", "0.6.5");
                            key.SetValue("Publisher", "GoodbyeDPI Turkey Project");
                            key.SetValue("DisplayIcon", exePath);
                            key.SetValue("InstallLocation", targetDir);
                            key.SetValue("UninstallString", "\"" + installedSetup + "\" --uninstall");
                            key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                            key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                        }
                    }

                    this.BeginInvoke((MethodInvoker)delegate
                    {
                        if (this.IsDisposed) return;
                        _isBusy = false;
                        _isDone = true;
                        _progressPct = 100;
                        _statusText = "Kurulum tamamlandı.";
                        this.Invalidate();
                    });
                }
                catch (Exception ex)
                {
                    this.BeginInvoke((MethodInvoker)delegate
                    {
                        if (this.IsDisposed) return;
                        _isBusy = false;
                        _isDone = false;
                        _hasError = true;
                        _statusText = "Hata: " + ex.Message;
                        this.Invalidate();
                    });
                }
            });
        }

        private void StartUninstallAsync()
        {
            _isBusy = true;
            _hasError = false;
            _progressPct = 10;
            _statusText = "Çalışan işlemler ve sürücüler durduruluyor...";
            this.Invalidate();

            string targetDir = _uninstallDir;
            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    StopExistingProcessesAndDriver();
                    PostProgress(40, "Kısayollar ve otomatik başlatma siliniyor...");

                    try
                    {
                        string deskLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory), "GoodbyeDPI Pro MAX.lnk");
                        if (File.Exists(deskLnk)) File.Delete(deskLnk);
                    }
                    catch {}

                    try
                    {
                        string startDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu), "Programs", "GoodbyeDPI Pro MAX");
                        if (Directory.Exists(startDir)) Directory.Delete(startDir, true);
                    }
                    catch {}

                    try
                    {
                        using (RegistryKey rk = Registry.CurrentUser.OpenSubKey(@"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", true))
                        {
                            if (rk != null) rk.DeleteValue("GoodbyeDPI_ProMAX", false);
                        }
                    }
                    catch {}

                    PostProgress(65, "Kayıt defteri kaldırılıyor...");
                    try { Registry.LocalMachine.DeleteSubKeyTree(UninstallRegPath, false); } catch {}

                    PostProgress(85, "Kurulum klasörü temizleniyor...");
                    if (Directory.Exists(targetDir))
                    {
                        try { Directory.Delete(targetDir, true); } catch {}
                    }

                    try
                    {
                        string selfPath = Application.ExecutablePath;
                        if (selfPath.StartsWith(Path.GetTempPath(), StringComparison.OrdinalIgnoreCase))
                        {
                            Program.MoveFileEx(selfPath, null, 4);
                        }
                    }
                    catch {}

                    this.BeginInvoke((MethodInvoker)delegate
                    {
                        if (this.IsDisposed) return;
                        _isBusy = false;
                        _isDone = true;
                        _progressPct = 100;
                        _statusText = "GoodbyeDPI Pro MAX bilgisayardan kaldırıldı.";
                        this.Invalidate();
                    });
                }
                catch (Exception ex)
                {
                    this.BeginInvoke((MethodInvoker)delegate
                    {
                        if (this.IsDisposed) return;
                        _isBusy = false;
                        _hasError = true;
                        _statusText = "Hata: " + ex.Message;
                        this.Invalidate();
                    });
                }
            });
        }

        private static GraphicsPath CreateRoundedPath(Rectangle rect, int radius)
        {
            GraphicsPath path = new GraphicsPath();
            int d = radius * 2;
            path.AddArc(rect.X, rect.Y, d, d, 180, 90);
            path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
            path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
            path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;

            using (Pen outerPen = new Pen(_border, 1f))
            {
                g.DrawRectangle(outerPen, 0, 0, this.Width - 1, this.Height - 1);
            }

            using (Font fTitle = new Font("Segoe UI Semibold", 13f))
            using (Font fSub = new Font("Segoe UI", 8.75f))
            using (SolidBrush bPrim = new SolidBrush(_textPrimary))
            using (SolidBrush bMut = new SolidBrush(_textMuted))
            {
                g.DrawString(_isUninstallMode ? "GoodbyeDPI Pro MAX Kaldır" : "GoodbyeDPI Pro MAX Kurulum", fTitle, bPrim, 24f, 18f);
                g.DrawString(_isUninstallMode ? "v0.6.5 • Kaldırma" : "v0.6.5 • Kurulum", fSub, bMut, 24f, 42f);
            }

            if (_closeHovered && !_isBusy)
            {
                using (GraphicsPath cp = CreateRoundedPath(_closeRect, 7))
                using (SolidBrush cb = new SolidBrush(Color.FromArgb(45, _rose.R, _rose.G, _rose.B)))
                {
                    g.FillPath(cb, cp);
                }
            }
            using (Pen xPen = new Pen((_closeHovered && !_isBusy) ? _rose : _textMuted, 1.7f))
            {
                xPen.StartCap = LineCap.Round;
                xPen.EndCap = LineCap.Round;
                g.DrawLine(xPen, _closeRect.X + 9, _closeRect.Y + 9, _closeRect.Right - 9, _closeRect.Bottom - 9);
                g.DrawLine(xPen, _closeRect.Right - 9, _closeRect.Y + 9, _closeRect.X + 9, _closeRect.Bottom - 9);
            }

            if (!_isUninstallMode)
            {
                using (Font fLbl = new Font("Segoe UI Semibold", 8.75f))
                using (SolidBrush bMut = new SolidBrush(_textMuted))
                {
                    g.DrawString("Kurulum Klasörü", fLbl, bMut, 24f, 74f);
                }

                using (GraphicsPath pBox = CreateRoundedPath(_pathBoxRect, 8))
                using (SolidBrush pBg = new SolidBrush(_card))
                using (Pen pBr = new Pen(_border, 1f))
                {
                    g.FillPath(pBg, pBox);
                    g.DrawPath(pBr, pBox);
                }
                using (Font fPath = new Font("Segoe UI", 9f))
                using (SolidBrush bPath = new SolidBrush(_textPrimary))
                {
                    StringFormat sf = new StringFormat();
                    sf.Alignment = StringAlignment.Near;
                    sf.LineAlignment = StringAlignment.Center;
                    sf.Trimming = StringTrimming.EllipsisPath;
                    Rectangle txtRect = new Rectangle(_pathBoxRect.X + 10, _pathBoxRect.Y, _pathBoxRect.Width - 20, _pathBoxRect.Height);
                    g.DrawString(_installDir, fPath, bPath, txtRect, sf);
                }

                using (GraphicsPath bPath = CreateRoundedPath(_browseRect, 8))
                using (SolidBrush bBg = new SolidBrush(_browseHovered ? _cardHover : _card))
                using (Pen bBr = new Pen(_browseHovered ? _accentHover : _border, 1f))
                {
                    g.FillPath(bBg, bPath);
                    g.DrawPath(bBr, bPath);
                }
                using (Font fBr = new Font("Segoe UI Semibold", 9f))
                using (SolidBrush tBr = new SolidBrush(_textPrimary))
                {
                    StringFormat sf = new StringFormat();
                    sf.Alignment = StringAlignment.Center;
                    sf.LineAlignment = StringAlignment.Center;
                    g.DrawString("Gözat...", fBr, tBr, _browseRect, sf);
                }

                DrawCheckRow(g, _chkDesktopRect, "Masaüstü kısayolu oluştur", _createDesktopShortcut, _hoveredCheck == 0);
                DrawCheckRow(g, _chkStartMenuRect, "Başlat Menüsü kısayolu oluştur", _createStartMenuShortcut, _hoveredCheck == 1);
                DrawCheckRow(g, _chkLaunchRect, "Kurulumdan sonra GoodbyeDPI Pro MAX'ı başlat", _launchAfterInstall, _hoveredCheck == 2);
            }
            else
            {
                Rectangle infoCard = new Rectangle(24, 96, 392, 130);
                using (GraphicsPath icp = CreateRoundedPath(infoCard, 10))
                using (SolidBrush icb = new SolidBrush(_card))
                using (Pen icpen = new Pen(_border, 1f))
                {
                    g.FillPath(icb, icp);
                    g.DrawPath(icpen, icp);
                }
                using (Font fInfo = new Font("Segoe UI", 9.25f))
                using (SolidBrush bInfo = new SolidBrush(_textMuted))
                {
                    g.DrawString(
                        "GoodbyeDPI Pro MAX dosyaları, WinDivert sürücüsü ve kısayollar kaldırılır.\n\nHedef Klasör:\n" + _uninstallDir,
                        fInfo, bInfo, new RectangleF(40f, 110f, 360f, 106f));
                }
            }

            using (Font fSt = new Font("Segoe UI", 8.5f))
            using (SolidBrush bSt = new SolidBrush(_hasError ? _rose : (_isDone ? _emerald : _textMuted)))
            {
                g.DrawString(_statusText, fSt, bSt, new RectangleF(24f, 245f, 392f, 18f));
            }
            using (GraphicsPath prBg = CreateRoundedPath(_progressRect, 5))
            using (SolidBrush prBrush = new SolidBrush(_card))
            {
                g.FillPath(prBrush, prBg);
            }
            if (_progressPct > 0)
            {
                int fillW = Math.Max(10, (int)(_progressRect.Width * (_progressPct / 100.0)));
                Rectangle fillRect = new Rectangle(_progressRect.X, _progressRect.Y, fillW, _progressRect.Height);
                using (GraphicsPath prFill = CreateRoundedPath(fillRect, 5))
                using (SolidBrush prColor = new SolidBrush(_hasError ? _rose : (_isDone ? _emerald : _accent)))
                {
                    g.FillPath(prColor, prFill);
                }
            }

            using (GraphicsPath actPath = CreateRoundedPath(_actionRect, 9))
            {
                Color c1 = _isBusy ? _cardHover : (_isDone ? Color.FromArgb(5, 150, 105) : (_actionHovered ? _accentHover : _accent));
                Color c2 = _isBusy ? _card : (_isDone ? Color.FromArgb(4, 120, 87) : (_actionHovered ? _accent : Color.FromArgb(109, 40, 217)));
                using (LinearGradientBrush grad = new LinearGradientBrush(_actionRect, c1, c2, LinearGradientMode.Vertical))
                {
                    g.FillPath(grad, actPath);
                }
                using (Pen bp = new Pen(_isBusy ? _border : (_isDone ? _emerald : _accentHover), 1f))
                {
                    g.DrawPath(bp, actPath);
                }
                string actText = _isBusy
                    ? (_isUninstallMode ? "Kaldırılıyor..." : "Kuruluyor...")
                    : (_isDone
                        ? (_isUninstallMode ? "Kapat" : (_launchAfterInstall ? "Bitir ve Başlat" : "Bitir"))
                        : (_isUninstallMode ? "Kaldırmayı Başlat" : "Kurulumu Başlat"));
                using (Font fAct = new Font("Segoe UI Semibold", 10f))
                using (SolidBrush bAct = new SolidBrush(_isBusy ? _textMuted : Color.White))
                {
                    StringFormat sf = new StringFormat();
                    sf.Alignment = StringAlignment.Center;
                    sf.LineAlignment = StringAlignment.Center;
                    g.DrawString(actText, fAct, bAct, _actionRect, sf);
                }
            }
        }

        private void DrawCheckRow(Graphics g, Rectangle rowRect, string label, bool isChecked, bool hovered)
        {
            Rectangle box = new Rectangle(rowRect.X, rowRect.Y + 4, 18, 18);
            using (GraphicsPath bp = CreateRoundedPath(box, 5))
            using (SolidBrush bg = new SolidBrush(isChecked ? _accent : (hovered ? _cardHover : _card)))
            using (Pen pen = new Pen(isChecked ? _accentHover : (hovered ? _accentHover : _border), 1.2f))
            {
                g.FillPath(bg, bp);
                g.DrawPath(pen, bp);
            }
            if (isChecked)
            {
                using (Pen cp = new Pen(Color.White, 2f))
                {
                    cp.StartCap = LineCap.Round;
                    cp.EndCap = LineCap.Round;
                    cp.LineJoin = LineJoin.Round;
                    g.DrawLines(cp, new Point[]
                    {
                        new Point(box.X + 4, box.Y + 9),
                        new Point(box.X + 8, box.Y + 13),
                        new Point(box.X + 14, box.Y + 5)
                    });
                }
            }
            using (Font f = new Font("Segoe UI", 9.25f))
            using (SolidBrush tb = new SolidBrush(_textPrimary))
            {
                g.DrawString(label, f, tb, rowRect.X + 28f, rowRect.Y + 4f);
            }
        }
    }
}
