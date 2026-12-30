using System.Windows;
namespace GreenAnt;

/// Lights that follow the laptop, and saving or restoring all your settings.
public partial class MainWindow
{
    // ---- lights that follow ----
    string? _follow; int _percent = -1, _gpuTemp;
    /// A game's own lighting comes first, then following, then your colour.
    LightChoice Shaded(LightChoice c) => _follow is { } f && _e.S.GameLights == null ? c with { Colour = f } : c;
    /// Only lights you have given a colour follow.
    LightChoice Seen(Light l) => _e.S.Lights.TryGetValue(l.Id, out var c) ? Shaded(c) : Choice(l);
    void FollowNow()
    {
        var now = LightFollower.Colour(_e.S.Follow, _e.Current, _percent, Math.Max(_cpuTemp, _gpuTemp)); if (now == _follow) return;
        _follow = now; SendAll(); ShowGlows();
    }
    void ShowGlows()
    {
        foreach (System.Windows.Controls.ListBoxItem i in LightList.Items)
            if (i is { Tag: Light l, Content: System.Windows.Controls.DockPanel d } && d.Children[0] is DevicePicture pic && _e.S.Lights.TryGetValue(l.Id, out var c)) { pic.Glow = Parse(Shaded(c).Colour); pic.Level = c.Brightness; }
        if (Picked is { } p) PickPicture.Glow = Parse(Seen(p).Colour);
    }
    void ShowFollow()
    {
        bool own = _e.S.Follow == LightFollow.Off, pick = own || Picked is { } l && !_e.S.Lights.ContainsKey(l.Id); // a light with no colour yet can still be given one
        FollowPick.SelectedIndex = (int)_e.S.Follow; PickColour.IsEnabled = pick; PickColour.Opacity = pick ? 1 : .35;
        FollowNote.Text = _e.S.Follow switch
        {
            LightFollow.Mode => "White for Battery Saver, blue for Quiet, green for Balanced and purple for Performance.",
            LightFollow.Battery => "Green when full, through yellow, to red when nearly empty.",
            LightFollow.Temperature => "Blue when cool to red when hot. On battery your own colours show, because checking would use power.",
            _ => "",
        } + (own ? "" : " Only lights you've given a colour will follow. Lights that use Windows' own lighting only follow while GreenAnt is in front.");
        FollowNote.Visibility = own ? Visibility.Collapsed : Visibility.Visible;
    }
    void FollowPicked(object o, System.Windows.Controls.SelectionChangedEventArgs a)
    {
        if (!_ready || FollowPick.SelectedIndex < 0) return; Follow((LightFollow)FollowPick.SelectedIndex);
    }
    void Follow(LightFollow f) { if (_e.S.Follow == f) return; _e.S.Follow = f; _e.Save(); ShowFollow(); FollowNow(); }

    // ---- your settings in a file ----
    void BackupSave(object o, RoutedEventArgs a)
    {
        var d = new Microsoft.Win32.SaveFileDialog { Title = "Save your GreenAnt settings", FileName = $"GreenAnt settings {DateTime.Now:yyyy-MM-dd}.json", Filter = "GreenAnt settings (*.json)|*.json" };
        if (d.ShowDialog(this) != true) return;
        try { File.WriteAllText(d.FileName, Backup.Write(_e.S)); BackupNote.Text = $"Saved {Path.GetFileName(d.FileName)}. It lists your games and lights, so look through it before you share it."; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { BackupNote.Text = "Couldn't save there. Try another folder."; }
    }
    async void BackupOpen(object o, RoutedEventArgs a)
    {
        var d = new Microsoft.Win32.OpenFileDialog { Title = "Choose a GreenAnt settings file", Filter = "GreenAnt settings (*.json)|*.json" };
        if (d.ShowDialog(this) == true) await RestoreFrom(d.FileName);
    }
    async Task RestoreFrom(string file)
    {
        Settings? s;
        try { s = Backup.Read(file); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { BackupNote.Text = "Couldn't open that file."; return; }
        if (s == null) { BackupNote.Text = "That isn't a GreenAnt settings file. Nothing was changed."; return; }
        LightsBack(); _playing = null; bool ac = _onAc; await Task.Run(() => _e.UseSettings(s, ac));
        ShowOptions(); UseTheme(Light); UseKeys(); ListLights(); ListGames(); _follow = null; FollowNow(); SendAll(); _sentMode = -1; LookForGames(); Refresh();
        BackupNote.Text = $"Restored {Path.GetFileName(file)}. Fan curves and the charge level aren't part of it.";
    }
}
