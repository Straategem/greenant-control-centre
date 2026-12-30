using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
namespace GreenAnt;

/// Lighting profiles: the colours and brightness of all your lights, saved under a name.
public partial class MainWindow
{
    void ListProfiles()
    {
        ProfileList.Items.Clear();
        foreach (var (name, lights) in _e.S.LightProfiles.OrderBy(p => p.Key, StringComparer.CurrentCultureIgnoreCase))
        {
            bool on = _e.S.Follow == LightFollow.Off && lights.All(l => _e.S.Lights.TryGetValue(l.Key, out var c) && c == l.Value);
            var row = new DockPanel { Margin = new Thickness(0, 0, 0, 6) };
            var del = new Button { Content = "Delete", Margin = new Thickness(6, 0, 0, 0) }; AutomationProperties.SetName(del, $"Delete {name}"); DockPanel.SetDock(del, Dock.Right);
            var use = new Button { Content = new TextBlock { Text = name, TextWrapping = TextWrapping.NoWrap, TextTrimming = TextTrimming.CharacterEllipsis } }; AutomationProperties.SetName(use, name);
            if (on) { use.SetResourceReference(BackgroundProperty, "Sel"); use.SetResourceReference(BorderBrushProperty, "Green"); }
            use.Click += (_, _) => { Follow(LightFollow.Off); UseProfile(name); };
            del.Click += (_, _) => { if (Equals(del.Content, "Delete")) { del.Content = "Sure?"; return; } _e.S.LightProfiles.Remove(name); _e.Save(); ProfileNote.Text = $"Deleted {name}."; ListProfiles(); };
            del.LostKeyboardFocus += (_, _) => del.Content = "Delete";
            row.Children.Add(del); row.Children.Add(use); ProfileList.Items.Add(row);
        }
    }
    void UseProfile(string name)
    {
        if (!_e.S.LightProfiles.TryGetValue(name, out var p)) return;
        foreach (var (id, c) in p) _e.S.Lights[id] = c; // lights that aren't in the profile keep their colour
        _e.Save(); foreach (var l in _lights.All) if (p.ContainsKey(l.Id)) Send(l, true);
        ProfileNote.Text = $"Using {name}."; ListLights();
    }
    void ProfileSave(object o, RoutedEventArgs a)
    {
        var name = ProfileName.Text.Trim(); var all = _e.S.LightProfiles;
        if (name.Length == 0) { ProfileNote.Text = "Type a name for the profile first."; ProfileName.Focus(); return; }
        if (_e.S.Lights.Count == 0) { ProfileNote.Text = "Pick a colour for at least one light first."; return; }
        var same = all.Keys.FirstOrDefault(k => k.Equals(name, StringComparison.OrdinalIgnoreCase));
        if (same == null && all.Count >= Settings.MaxProfiles) { ProfileNote.Text = $"You can keep {Settings.MaxProfiles} profiles. Delete one first."; return; }
        if (same != null) all.Remove(same); all[name] = new(_e.S.Lights); _e.Save();
        ProfileNote.Text = same == null ? $"Saved {name}." : $"Updated {name}."; ProfileName.Text = ""; ListProfiles();
    }
    void ProfileKey(object o, KeyEventArgs a) { if (a.Key == Key.Enter) ProfileSave(o, a); }
}
