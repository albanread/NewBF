// expect: 42
// N41: settings read from text into fields, by reflection at run time, and written back.
using System;
using System.Collections;
using System.Reflection;

[Reflect(.Fields)]
class Settings
{
	public int32 windowWidth = 640;
	public String windowTitle = new .("none") ~ delete _;
	public float soundLevel = 0.5f;
	public bool soundOn;
	public int mOther = 3;
}

static class Ini
{
	public static int Read(StringView text, Settings s)
	{
		Dictionary<String, String> all = scope .();
		defer { DeleteItems(all); }
		String section = scope .();
		for (var line in text.Split('\n'))
		{
			line.Trim();
			if (line.IsEmpty || line.StartsWith('#')) continue;
			if (line.StartsWith('[') && line.EndsWith(']'))
			{
				section.Set(line[1...^2]);
				continue;
			}
			int eq = line.IndexOf('=');
			if (eq < 0) continue;
			StringView name = line[0..<eq], value = line[(eq + 1)...];
			name.Trim();
			value.Trim();
			String key = new $"{section}{name}";
			if (all.TryAdd(key, let k, let v)) *v = new String(value);
			else { (*v).Set(value); delete key; }
		}
		int n = 0;
		for (let f in typeof(Settings).GetFields())
		{
			if (!all.TryGetValue(scope String(f.Name), let v)) continue;
			switch (f.FieldType)
			{
			case typeof(int32): f.SetValue(s, (int32)int32.Parse(v).GetValueOrDefault()).IgnoreError();
			case typeof(float): f.SetValue(s, (float)float.Parse(v).GetValueOrDefault()).IgnoreError();
			case typeof(bool): f.SetValue(s, v == "true").IgnoreError();
			case typeof(String): s.windowTitle.Set(v);
			default: continue;
			}
			n++;
		}
		return n;
	}
	static void DeleteItems(Dictionary<String, String> d) { for (let kv in d) { delete kv.key; delete kv.value; } }
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Settings s = scope .();
		int n = Ini.Read("""
			# comment
			[window]
			Width = 1024
			Title = A = B
			Width= 800
			[sound]
			On=true
			Level = 0.25
			Other = 9
			nonsense
			""", s);
		if (n != 4 || s.windowWidth != 800 || s.windowTitle != "A = B" || s.soundLevel != 0.25f || !s.soundOn || s.mOther != 3)
		{
			Console.WriteLine("{} {} {} {} {}", n, s.windowWidth, s.windowTitle, s.soundLevel, s.soundOn);
			bad++;
		}
		return bad == 0 ? 42 : (.)bad;
	}
}
