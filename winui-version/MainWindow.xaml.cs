using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shapes;

namespace WinRadialGuide;

public partial class MainWindow : Window
{
    private const int WH_KEYBOARD_LL = 13;
    private const int WM_KEYDOWN = 0x0100;
    private const int WM_KEYUP = 0x0101;
    private const int WM_SYSKEYDOWN = 0x0104;
    private const int WM_SYSKEYUP = 0x0105;
    private const int VK_LWIN = 0x5B;
    private const int VK_RWIN = 0x5C;
    private const int VK_ESCAPE = 0x1B;

    private IntPtr _hookId = IntPtr.Zero;
    private LowLevelKeyboardProc? _hookProc;
    private volatile bool _winPressed;
    private volatile bool _otherKeyPressed;
    private long _pressEpoch;
    private const int HoldDurationMs = 400;

    private static readonly (string Letter, string Desc, string ColorHex)[] Shortcuts =
    {
        ("A", "Быстрые настройки", "#7C3AED"),
        ("B", "Фокус на трее", "#2563EB"),
        ("C", "Copilot / Поиск", "#0891B2"),
        ("D", "Рабочий стол", "#16A34A"),
        ("E", "Проводник", "#D97706"),
        ("F", "Центр отзывов", "#DB2777"),
        ("G", "Xbox Game Bar", "#65A30D"),
        ("H", "Голосовой ввод", "#9333EA"),
        ("I", "Параметры", "#0284C7"),
        ("J", "Recall (Win 11)", "#EA580C"),
        ("K", "Трансляция", "#059669"),
        ("L", "Блокировка ПК", "#DC2626"),
        ("M", "Свернуть окна", "#2563EB"),
        ("N", "Уведомления", "#7C3AED"),
        ("O", "Ориентация", "#D97706"),
        ("P", "Проецирование", "#16A34A"),
        ("Q", "Поиск Windows", "#0891B2"),
        ("R", "Выполнить", "#DC2626"),
        ("S", "Поиск", "#0284C7"),
        ("T", "Панель задач", "#9333EA"),
        ("U", "Спец. возм.", "#059669"),
        ("V", "Буфер обмена", "#65A30D"),
        ("W", "Виджеты", "#0891B2"),
        ("X", "Быстрые ссылки", "#D97706"),
        ("Y", "Mixed Reality", "#DB2777"),
        ("Z", "Snap Layouts", "#16A34A"),
    };

    public MainWindow()
    {
        InitializeComponent();
        BuildRadialMenu();
        Loaded += (_, _) =>
        {
            ApplyRoundAcrylic();
            PositionRight();
            Hide();
            InstallHook();
        };
        Closed += (_, _) => UnhookWindowsHookEx(_hookId);
    }

    private void PositionRight()
    {
        var workArea = SystemParameters.WorkArea;
        Left = workArea.Right - Width - 40;
        Top = workArea.Top + (workArea.Height - Height) / 2;
    }

    private void ApplyRoundAcrylic()
    {
        var hwnd = new WindowInteropHelper(this).Handle;
        var source = PresentationSource.FromVisual(this);
        double scale = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
        int w = (int)(Width * scale);
        int h = (int)(Height * scale);

        IntPtr hrgn = CreateEllipticRgn(0, 0, w, h);
        SetWindowRgn(hwnd, hrgn, true);

        int darkMode = 1; // DWMWA_USE_IMMERSIVE_DARK_MODE
        DwmSetWindowAttribute(hwnd, 20, ref darkMode, sizeof(int));

        int backdropType = 3; // DWMSBT_TRANSIENTWINDOW (Acrylic)
        DwmSetWindowAttribute(hwnd, 38, ref backdropType, sizeof(int));
    }

    private void BuildRadialMenu()
    {
        RadialCanvas.Children.Clear();
        double cx = 315, cy = 315, radius = 240;

        for (int i = 0; i < Shortcuts.Length; i++)
        {
            var (letter, desc, colorHex) = Shortcuts[i];
            double angle = (i / (double)Shortcuts.Length) * Math.PI * 2 - Math.PI / 2;
            double x = cx + Math.Cos(angle) * radius;
            double y = cy + Math.Sin(angle) * radius;
            var color = (Color)ColorConverter.ConvertFromString(colorHex);
            var brush = new SolidColorBrush(color);

            var line = new Line
            {
                X1 = cx,
                Y1 = cy,
                X2 = x,
                Y2 = y,
                Stroke = new SolidColorBrush(Color.FromArgb(110, color.R, color.G, color.B)),
                StrokeThickness = 1.8
            };
            RadialCanvas.Children.Add(line);

            var card = new Border
            {
                Width = 68,
                Height = 56,
                CornerRadius = new CornerRadius(12),
                Background = new SolidColorBrush(Color.FromArgb(225, 30, 41, 59)),
                BorderBrush = brush,
                BorderThickness = new Thickness(1.8),
                Cursor = Cursors.Hand,
                Effect = new System.Windows.Media.Effects.DropShadowEffect
                {
                    Color = color,
                    BlurRadius = 14,
                    ShadowDepth = 0,
                    Opacity = 0.75
                },
                Child = new StackPanel
                {
                    VerticalAlignment = VerticalAlignment.Center,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    Children =
                    {
                        new TextBlock
                        {
                            Text = letter,
                            Foreground = brush,
                            FontSize = 14,
                            FontWeight = FontWeights.Bold,
                            HorizontalAlignment = HorizontalAlignment.Center
                        },
                        new TextBlock
                        {
                            Text = $"Win + {letter}",
                            Foreground = Brushes.White,
                            FontSize = 9,
                            FontWeight = FontWeights.SemiBold,
                            HorizontalAlignment = HorizontalAlignment.Center
                        },
                        new TextBlock
                        {
                            Text = desc,
                            Foreground = new SolidColorBrush(Color.FromRgb(203, 213, 225)),
                            FontSize = 8,
                            TextAlignment = TextAlignment.Center,
                            TextTrimming = TextTrimming.CharacterEllipsis,
                            MaxWidth = 60
                        }
                    }
                }
            };

            card.MouseEnter += (_, _) =>
            {
                card.RenderTransformOrigin = new Point(0.5, 0.5);
                card.RenderTransform = new ScaleTransform(1.28, 1.28);
                Panel.SetZIndex(card, 20);
            };
            card.MouseLeave += (_, _) =>
            {
                card.RenderTransform = Transform.Identity;
                Panel.SetZIndex(card, 1);
            };
            card.MouseLeftButtonUp += (_, e) =>
            {
                e.Handled = true;
                Hide();
            };

            Canvas.SetLeft(card, x - card.Width / 2);
            Canvas.SetTop(card, y - card.Height / 2);
            RadialCanvas.Children.Add(card);
        }
    }

    private void Window_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (e.ButtonState == MouseButtonState.Pressed)
            DragMove();
    }

    private void InstallHook()
    {
        _hookProc = HookCallback;
        using var curProcess = Process.GetCurrentProcess();
        using var curModule = curProcess.MainModule!;
        _hookId = SetWindowsHookEx(WH_KEYBOARD_LL, _hookProc, GetModuleHandle(curModule.ModuleName), 0);
    }

    private IntPtr HookCallback(int nCode, IntPtr wParam, IntPtr lParam)
    {
        if (nCode >= 0)
        {
            int msg = wParam.ToInt32();
            int vkCode = Marshal.ReadInt32(lParam);
            bool isWin = vkCode == VK_LWIN || vkCode == VK_RWIN;

            if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN)
            {
                if (isWin)
                {
                    if (!_winPressed)
                    {
                        _winPressed = true;
                        _otherKeyPressed = false;
                        long epoch = Interlocked.Increment(ref _pressEpoch);
                        Task.Run(async () =>
                        {
                            await Task.Delay(HoldDurationMs);
                            if (_winPressed && !_otherKeyPressed && Interlocked.Read(ref _pressEpoch) == epoch)
                            {
                                Dispatcher.Invoke(() =>
                                {
                                    Show();
                                    Activate();
                                });
                            }
                        });
                    }
                }
                else if (_winPressed)
                {
                    _otherKeyPressed = true;
                    Dispatcher.Invoke(Hide);
                }
                else if (vkCode == VK_ESCAPE && IsVisible)
                {
                    Dispatcher.Invoke(Hide);
                }
            }
            else if (msg == WM_KEYUP || msg == WM_SYSKEYUP)
            {
                if (isWin)
                {
                    _winPressed = false;
                    Interlocked.Increment(ref _pressEpoch);
                    if (IsVisible)
                        Dispatcher.Invoke(Hide);
                }
            }
        }
        return CallNextHookEx(_hookId, nCode, wParam, lParam);
    }

    private delegate IntPtr LowLevelKeyboardProc(int nCode, IntPtr wParam, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential)]
    private struct AccentPolicy
    {
        public int AccentState;
        public int AccentFlags;
        public uint GradientColor;
        public int AnimationId;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct WindowCompositionAttributeData
    {
        public int Attribute;
        public IntPtr Data;
        public int SizeOfData;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr SetWindowsHookEx(int idHook, LowLevelKeyboardProc lpfn, IntPtr hMod, uint dwThreadId);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool UnhookWindowsHookEx(IntPtr hhk);

    [DllImport("user32.dll")]
    private static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern IntPtr GetModuleHandle(string lpModuleName);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateEllipticRgn(int nLeftRect, int nTopRect, int nRightRect, int nBottomRect);

    [DllImport("user32.dll")]
    private static extern int SetWindowRgn(IntPtr hWnd, IntPtr hRgn, bool bRedraw);

    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);
}
