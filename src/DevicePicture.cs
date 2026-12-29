using System.Windows;
using System.Windows.Media;
namespace GreenAnt;

enum DeviceKind { Other, LaptopKeyboard, LaptopBar, Keyboard, Mouse, Headset, Controller, Speaker, Microphone, Computer }

/// A small drawing of a device with its lit parts in the colour and brightness you picked. Drawn here, so no image files are needed.
sealed class DevicePicture : FrameworkElement
{
    const double W = 120, H = 76;
    static DependencyProperty Prop(string n, Type t, object? d) => DependencyProperty.Register(n, t, typeof(DevicePicture), new FrameworkPropertyMetadata(d, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty KindProperty = Prop(nameof(Kind), typeof(DeviceKind), DeviceKind.Other), GlowProperty = Prop(nameof(Glow), typeof(Color?), null), LevelProperty = Prop(nameof(Level), typeof(int), 100),
        BodyProperty = Prop(nameof(Body), typeof(Brush), null), EdgeProperty = Prop(nameof(Edge), typeof(Brush), null);
    public DeviceKind Kind { get => (DeviceKind)GetValue(KindProperty); set => SetValue(KindProperty, value); }
    /// The light's colour, or null when none has been picked yet.
    public Color? Glow { get => (Color?)GetValue(GlowProperty); set => SetValue(GlowProperty, value); }
    public int Level { get => (int)GetValue(LevelProperty); set => SetValue(LevelProperty, value); }
    public Brush? Body { get => (Brush?)GetValue(BodyProperty); set => SetValue(BodyProperty, value); }
    public Brush? Edge { get => (Brush?)GetValue(EdgeProperty); set => SetValue(EdgeProperty, value); }
    public DevicePicture() { SetResourceReference(BodyProperty, "Well"); SetResourceReference(EdgeProperty, "Dim"); IsHitTestVisible = false; }

    /// For devices that don't say what they are, go by their name.
    public static DeviceKind FromName(string name)
    {
        bool Has(params string[] words) => words.Any(w => name.Contains(w, StringComparison.OrdinalIgnoreCase));
        return Has("headset", "headphone") ? DeviceKind.Headset : Has("keyboard", "keypad") ? DeviceKind.Keyboard : Has("mouse") ? DeviceKind.Mouse : Has("controller", "gamepad") ? DeviceKind.Controller
            : Has("speaker", "soundbar") ? DeviceKind.Speaker : Has("microphone") ? DeviceKind.Microphone : DeviceKind.Other;
    }

    protected override void OnRender(DrawingContext d)
    {
        double s = Math.Min(ActualWidth / W, ActualHeight / H); if (s <= 0) return;
        d.PushTransform(new TranslateTransform((ActualWidth - W * s) / 2, (ActualHeight - H * s) / 2)); d.PushTransform(new ScaleTransform(s, s));
        var edge = new Pen(Edge, 2) { LineJoin = PenLineJoin.Round, StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round };
        // Unlit parts are a faint outline colour. Lit parts never fade out completely, so a dim light is still easy to see.
        bool on = Glow != null && Level > 0; var c = Glow ?? Colors.Gray;
        Brush lit = on ? new SolidColorBrush(c) { Opacity = 0.45 + 0.55 * Math.Clamp(Level, 0, 100) / 100 } : Faint(0.35), halo = on ? new SolidColorBrush(c) { Opacity = 0.05 + 0.2 * Math.Clamp(Level, 0, 100) / 100 } : Brushes.Transparent;
        void Box(Brush? b, Pen? p, double x, double y, double w, double h, double r) => d.DrawRoundedRectangle(b, p, new Rect(x, y, w, h), r, r);
        void Path(Brush? b, Pen? p, string g) => d.DrawGeometry(b, p, Geometry.Parse(g));
        void Dot(Brush? b, Pen? p, double x, double y, double r) => d.DrawEllipse(b, p, new Point(x, y), r, r);
        Pen Line(Brush b, double w) => new(b, w) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round, LineJoin = PenLineJoin.Round };
        void Strip(string g, double w) { Path(null, Line(halo, w * 3), g); Path(null, Line(lit, w), g); }
        void Ring(double x, double y, double r, double w) { Dot(null, new Pen(halo, w * 3), x, y, r); Dot(null, new Pen(lit, w), x, y, r); }

        switch (Kind)
        {
            case DeviceKind.LaptopKeyboard or DeviceKind.LaptopBar:
                bool keys = Kind == DeviceKind.LaptopKeyboard;
                Box(Body, edge, 27, 3, 66, 34, 4); Path(Body, edge, "M22,40 L98,40 L114,68 L6,68 Z");
                for (int r = 0; r < 3; r++)
                {
                    double y = 43.5 + r * 5.6, left = 25 - r * 3.2, wide = 120 - 2 * left, step = wide / 11; // rows widen towards you
                    if (keys) Box(halo, null, left - 2, y - 1.5, wide + 4, 7, 3);
                    for (int k = 0; k < 11; k++) Box(keys ? lit : Faint(0.3), null, left + k * step + 0.8, y, step - 1.6, 3.8, 1);
                }
                Box(null, new Pen(Faint(0.6), 1.2), 49, 61, 22, 5, 1.5);
                if (!keys) Strip("M8,71 L112,71", 3.4);
                break;
            case DeviceKind.Keyboard:
                Box(halo, null, 1, 13, 118, 50, 10); Box(Body, edge, 4, 16, 112, 44, 6);
                for (int r = 0; r < 4; r++) for (int k = 0; k < 13; k++)
                    { if (r == 3 && k is > 3 and < 9) continue; Box(lit, null, 9.5 + k * 7.85, 21.5 + r * 8.8, 6, 6.4, 1.4); }
                Box(lit, null, 9.5 + 4 * 7.85, 21.5 + 3 * 8.8, 5 * 7.85 - 1.85, 6.4, 1.4);
                break;
            case DeviceKind.Mouse:
                Path(Body, edge, "M60,3 C76,3 82,13 82,28 C82,38 84,42 84,50 C84,65 74,73 60,73 C46,73 36,65 36,50 C36,42 38,38 38,28 C38,13 44,3 60,3 Z");
                Path(null, new Pen(Edge, 1.4), "M60,3 L60,12 M60,27 L60,34 M38.5,34 C48,38 72,38 81.5,34");
                Strip("M60,15 L60,24", 5); Strip("M41,44 C40,56 45,64 52,67.5 M79,44 C80,56 75,64 68,67.5", 3); Ring(60, 52, 6, 3.4);
                break;
            case DeviceKind.Headset:
                Path(null, Line(Edge ?? Brushes.Gray, 5), "M31,42 C31,-5 89,-5 89,42"); Box(Body, edge, 20, 36, 20, 34, 8); Box(Body, edge, 80, 36, 20, 34, 8);
                Path(null, edge, "M90,70 C86,75 74,74 68,73"); Strip("M30,45 L30,61 M90,45 L90,61", 5);
                break;
            case DeviceKind.Controller:
                Path(Body, edge, "M36,14 C44,12 48,17 60,17 C72,17 76,12 84,14 C98,17 108,45 107,60 C106,71 95,71 89,62 C84,54 80,50 72,50 L48,50 C40,50 36,54 31,62 C25,71 14,71 13,60 C12,45 22,17 36,14 Z");
                Path(null, Line(Faint(0.8), 3.4), "M38,25 L38,37 M32,31 L44,31"); Dot(Faint(0.8), null, 82, 24.5, 2.8); Dot(Faint(0.8), null, 82, 37.5, 2.8); Dot(Faint(0.8), null, 75.5, 31, 2.8); Dot(Faint(0.8), null, 88.5, 31, 2.8);
                Strip("M52,26 L68,26", 5);
                break;
            case DeviceKind.Speaker:
                foreach (int x in new[] { 18, 68 }) { Box(Body, edge, x, 4, 34, 66, 6); Dot(null, new Pen(Edge, 1.6), x + 17, 19, 6); Ring(x + 17, 47, 11, 3.6); }
                break;
            case DeviceKind.Microphone:
                Path(null, edge, "M38,32 C38,64 82,64 82,32 M60,56 L60,70 M44,71 L76,71"); Box(Body, edge, 46, 3, 28, 45, 14); Strip("M52,22 L68,22 M52,29 L68,29", 3.2);
                break;
            case DeviceKind.Computer:
                Box(Body, edge, 33, 3, 54, 69, 5); Ring(60, 23, 12, 3.6); Ring(60, 52, 12, 3.6); Dot(Faint(0.5), null, 60, 23, 3); Dot(Faint(0.5), null, 60, 52, 3);
                break;
            default: // a light strip with separate lights
                Path(null, Line(Edge ?? Brushes.Gray, 17), "M16,52 C38,8 78,82 104,24"); Path(null, Line(Body ?? Brushes.Gray, 13), "M16,52 C38,8 78,82 104,24");
                foreach (var p in new Point[] { new(18, 48.5), new(33, 36.5), new(51, 38), new(69, 46), new(87, 44), new(101, 29.5) }) { Dot(halo, null, p.X, p.Y, 9); Dot(lit, null, p.X, p.Y, 4.2); }
                break;
        }
        d.Pop(); d.Pop();
        Brush Faint(double o) { var b = (Edge ?? Brushes.Gray).CloneCurrentValue(); b.Opacity = o; return b; }
    }
}
