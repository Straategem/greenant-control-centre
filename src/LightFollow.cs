namespace GreenAnt;

enum LightFollow { Off, Mode, Battery, Temperature }

/// Colours that follow what the laptop is doing. Your own colours are kept, and come back when this is off.
static class LightFollower
{
    /// Null means there's nothing to show, so your own colour is used.
    public static string? Colour(LightFollow f, Mode mode, int battery, int temperature) => f switch
    {
        LightFollow.Mode => mode switch { Mode.Saver => "#FFFFFF", Mode.Quiet => "#0050FF", Mode.Balanced => "#00FF40", _ => "#A000FF" }, // the performance button's colours
        LightFollow.Battery when battery is >= 0 and <= 100 => Hue(120 * (battery / 10) / 10),                 // red when empty to green when full
        LightFollow.Temperature when temperature is > 0 and < 130 => Hue(200 - 200 * (Math.Clamp(temperature, 45, 95) - 45) / 5 / 10), // blue at 45 °C to red at 95 °C
        _ => null,
    };
    static string Hue(int h)
    {
        int up = 255 * (h % 60) / 60, down = 255 - up;
        var (r, g, b) = (h / 60) switch { 0 => (255, up, 0), 1 => (down, 255, 0), 2 => (0, 255, up), _ => (0, down, 255) };
        return $"#{r:X2}{g:X2}{b:X2}";
    }
}
