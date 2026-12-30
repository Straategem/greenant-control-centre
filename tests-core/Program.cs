using GreenAnt;

// Plain checks that run on Windows, macOS and Linux.
int ok = 0, bad = 0;
void Is(string what, object? got, object? want) { if (Equals(got, want)) ok++; else { bad++; Console.WriteLine($"FAIL {what}: got {got ?? "nothing"}, wanted {want ?? "nothing"}"); } }
var today = new DateOnly(2026, 12, 30);
Pc Make(Os os, params Device[] d) => new(os, "Test", "", "", "", 8, 16, true, [.. d], []);

// Text clean-up
Is("placeholder", Scanner.Clean(" To Be Filled  By O.E.M. "), ""); Is("marks", Scanner.Clean("Intel(R) Core(TM)  i9®"), "Intel Core i9");

// Advice
Device nv = new(Part.Graphics, "NVIDIA GeForce RTX 4090", "NVIDIA", @"PCI\VEN_10DE&DEV_2757", "572.83", new(2025, 3, 14)), bt = new(Part.Bluetooth, "Bluetooth radio", "Intel", @"USB\VID_8087&PID_0033", "1", new(2026, 3, 28));
var old = Advice.For(Make(Os.Windows, nv), null, today); Is("old graphics", old.Count, 1); Is("old level", old[0].Level, Level.Look); Is("old link", old[0].Link, "https://www.nvidia.com/drivers/"); Is("old age", old[0].Text.Contains("21 months"), true);
Is("recent graphics", Advice.For(Make(Os.Windows, nv with { Date = new(2026, 6, 1) }), null, today)[0].Level, Level.Good);
Is("unknown maker has no link", Advice.For(Make(Os.Windows, nv with { Name = "Mystery", Maker = "Someone" }), null, today)[0].Link, null);
Offer o = new(@"usb\vid_8087&pid_0033", "Bluetooth", "Intel", new(2026, 10, 28), "OtherHardware");
Is("newer offer", Advice.Newer(Make(Os.Windows, bt), [o]).Count, 1); Is("older offer ignored", Advice.Newer(Make(Os.Windows, bt), [o with { Date = new(2024, 1, 1) }]).Count, 0);
Is("extension ignored", Advice.Newer(Make(Os.Windows, bt), [o with { Kind = "Extension" }]).Count, 0); Is("absent device ignored", Advice.Newer(Make(Os.Windows, nv), [o]).Count, 0); Is("empty id ignored", Advice.Newer(Make(Os.Windows, bt), [o with { Id = "" }]).Count, 0);
Is("newest offer wins", Advice.Newer(Make(Os.Windows, bt), [o, o with { Date = new(2026, 11, 1) }])[0].Offer.Date, new DateOnly(2026, 11, 1));
Is("one tip per card", Advice.For(Make(Os.Windows, nv), [new(@"pci\ven_10de&dev_2757", "x", "NVIDIA", new(2026, 9, 1), "Video")], today).Count, 1);
var broken = Advice.For(Make(Os.Windows, nv, new(Part.Other, "Unknown device", "", "x", Problem: "No driver is installed")), null, today); Is("faults first", broken[0].Level, Level.Fix); Is("fault link", broken[0].Link, Advice.OptionalUpdates);
Is("no Windows link on Linux", Advice.For(Make(Os.Linux, nv with { Problem = "No driver is running it" }), null, today)[0].Link, null);
Is("nouveau", Advice.For(Make(Os.Linux, nv with { Driver = "nouveau, part of Linux 6", Date = null }), null, today)[0].Level, Level.Look);
Is("all fine", Advice.For(Make(Os.Mac), null, today)[0].Title, "Nothing needs attention");
Is("months", Advice.Months(new(2025, 3, 14), today), 21); Is("month not finished", Advice.Months(new(2026, 1, 31), new(2026, 2, 28)), 0);

// Lights
var gear = LightGear.Find([new(0x046D, 0xC547, "G502 X PLUS"), new(0x046D, 0xC547, "USB Input Device"), new(0x046D, 0xC547, "LIGHTSPEED Receiver"), new(0x046D, 0x0825, "Webcam C270"), new(0x1532, 0x0084, ""), new(0x8087, 0x0033, "Radio")]);
Is("gear count", gear.Count, 2); Is("gear name", gear[0].Name, "G502 X PLUS"); Is("unnamed gear", gear[1].Name, "Razer device"); Is("gear id", gear[0].Is(@"\\?\hid#vid_046d&pid_c547#x"), true);

// Windows values
if (OperatingSystem.IsWindows())
{
    Is("nvidia version", WindowsScan.Version("NVIDIA GeForce RTX 4090", "32.0.15.7283"), "572.83"); Is("other version", WindowsScan.Version("Realtek", "10.69.1"), "10.69.1");
    Is("date", WindowsScan.Date("20250314000000.000000-000"), new DateOnly(2025, 3, 14)); Is("bad date", WindowsScan.Date("nonsense"), null);
    Is("usb id", WindowsScan.UsbId(@"USB\VID_046D&PID_C547\5"), (0x046D, 0xC547)); Is("no usb id", WindowsScan.UsbId(@"PCI\VEN_8086"), null); Is("switched off is fine", WindowsScan.Problem(22), null); Is("missing driver", WindowsScan.Problem(28), "No driver is installed");
}

// A pretend Linux laptop
var root = Directory.CreateTempSubdirectory("greenant-test").FullName;
try
{
    void Put(string p, string text) { var f = Path.Combine(root, p); Directory.CreateDirectory(Path.GetDirectoryName(f)!); File.WriteAllText(f, text + "\n"); }
    Put("etc/os-release", "NAME=x\nPRETTY_NAME=\"Test Linux 1\""); Put("proc/sys/kernel/osrelease", "6.8.0"); Put("proc/cpuinfo", "processor : 0\nmodel name\t: AMD Ryzen 9"); Put("proc/meminfo", "MemTotal:       32768000 kB");
    Put("sys/class/dmi/id/sys_vendor", "Maker"); Put("sys/class/dmi/id/product_name", "Default string"); Put("usr/share/misc/pci.ids", "# list\n10de  NVIDIA Corporation\n\t2757  GeForce RTX 4090\n\t\t1234 5678  Sub\nC 03  Display");
    Put("sys/bus/pci/devices/a/class", "0x030000"); Put("sys/bus/pci/devices/a/vendor", "0x10de"); Put("sys/bus/pci/devices/a/device", "0x2757"); Put("sys/bus/pci/devices/b/class", "0x060000"); Put("sys/bus/pci/devices/b/vendor", "0x8086"); Put("sys/bus/pci/devices/b/device", "0x0001");
    Put("sys/bus/usb/devices/1/idVendor", "1b1c"); Put("sys/bus/usb/devices/1/idProduct", "1b2d"); Put("sys/bus/usb/devices/1/product", "Corsair K95"); Put("sys/class/power_supply/m/type", "Battery"); Put("sys/class/power_supply/m/scope", "Device");
    var l = LinuxScan.Read(root); Is("linux name", l.System, "Test Linux 1, Linux 6.8.0"); Is("linux title", l.Title, "Maker"); Is("linux cpu", l.Processor, "AMD Ryzen 9"); Is("linux memory", l.MemoryGb, 31.0); Is("mouse battery ignored", l.Battery, false);
    Is("linux devices", l.Devices.Count, 1); Is("linux card", l.Devices[0].Name, "NVIDIA GeForce RTX 4090"); Is("linux no driver", l.Devices[0].Problem, "No driver is running it"); Is("linux light", LightGear.Find(l.Usb).Single().Name, "Corsair K95");
    Put("sys/class/power_supply/b/type", "Battery"); Is("linux battery", LinuxScan.Read(root).Battery, true); Is("empty Linux", LinuxScan.Read(Path.Combine(root, "nothing")).Devices.Count, 0);
}
finally { Directory.Delete(root, true); } // the pretend files made above

// A pretend Mac
var mac = MacScan.From("""{"SPHardwareDataType":[{"machine_name":"MacBook Pro"}],"SPDisplaysDataType":[{"_name":"x","sppci_model":"Apple M3"}],"SPUSBDataType":[{"_name":"Bus","_items":[{"_name":"G915","vendor_id":"0x046d  (Logitech Inc.)","product_id":"0xc33e"}]}]}""", "Mac15,3", "Apple M3", 17179869184, "15.1", true);
Is("mac title", mac.Title, "Apple MacBook Pro (Mac15,3)"); Is("mac memory", mac.MemoryGb, 16.0); Is("mac graphics", mac.Devices[0].Name, "Apple M3"); Is("mac usb", mac.Usb.Single(), new Usb(0x046D, 0xC33E, "G915")); Is("mac bad json", MacScan.From("", "m", "c", 0, "15", false).Devices.Count, 0);

// This computer, whatever it is
var real = Scanner.Read(); Is("system", real.Os, OperatingSystem.IsWindows() ? Os.Windows : OperatingSystem.IsMacOS() ? Os.Mac : Os.Linux); Is("has processor", real.Processor.Length > 0, true); Is("has memory", real.MemoryGb > 0, true); Is("report", Report.Text(real, Advice.For(real, null, today)).Length > 100, true);
if (!OperatingSystem.IsWindows()) Is("no driver search", DriverSearch.Ask(false), null);
Console.WriteLine($"{ok} passed, {bad} failed"); return bad == 0 ? 0 : 1;
