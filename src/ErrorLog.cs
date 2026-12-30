namespace GreenAnt;

/// Keeps a small list of problems in data\errors.log on this PC, so they can be fixed. It is never sent anywhere.
static class ErrorLog
{
    const int MaxBytes = 200_000; static readonly object Lock = new(); static readonly Queue<DateTime> Recent = new();
    public static string File => Path.Combine(AppContext.BaseDirectory, "data", "errors.log");
    /// Folder names often hold a person's name, and people may share this file.
    public static string Private(string text) { var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile); return home.Length < 4 ? text : text.Replace(home, "%USERPROFILE%", StringComparison.OrdinalIgnoreCase); }
    /// Notes the problem. Returns false when problems come so fast that carrying on makes no sense.
    public static bool Note(Exception e, DateTime? at = null)
    {
        lock (Lock)
        {
            var now = at ?? DateTime.Now; while (Recent.Count > 0 && now - Recent.Peek() > TimeSpan.FromMinutes(1)) Recent.Dequeue(); Recent.Enqueue(now);
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(File)!); if (new FileInfo(File) is { Exists: true, Length: > MaxBytes }) System.IO.File.Move(File, File + ".old", true);
                System.IO.File.AppendAllText(File, $"{now:yyyy-MM-dd HH:mm:ss}  {Private(e.ToString())}\n\n");
            }
            catch (Exception x) when (x is IOException or UnauthorizedAccessException) { }
            return Recent.Count <= 10;
        }
    }
}
