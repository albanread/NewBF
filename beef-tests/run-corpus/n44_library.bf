// expect: 0
// N44: Guid, Lazy, StringStream, OSVersion, String.Join and Concat.
using System;
using System.Collections;
using System.IO;

class Thing {
	public static int sMade, sGone;
	public int mV = 3;
	public this() { sMade++; }
	public ~this() { sGone++; }
}

class Program {
	static int sAsked;

	static int Main() {
		let g = Guid(0x550e8400, 0xe29b, 0x41d4, 0xa7, 0x16, 0x44, 0x66, 0x55, 0x44, 0x00, 0x00);
		String s = scope .();
		g.ToString(s);
		if (s != "550e8400-e29b-41d4-a716-446655440000") return 1;
		for (let form in "NDBPX") {
			s.Clear();
			g.ToString(s, form);
			if (!(Guid.Parse(s) case .Ok(g))) return 2;
		}
		if (Guid.Parse("550e8400") case .Ok) return 3;
		let a = Guid.Create();
		let b = Guid.Create();
		if (a == b || !a.IsSet || Guid.Empty.IsSet) return 4;
		let names = scope Dictionary<Guid, int>();
		names[a] = 1;
		names[b] = 2;
		if (names[a] != 1 || names[b] != 2) return 5;

		{
			let lazy = scope Lazy<int>(.Lock, new () => { sAsked++; return 7; });
			if (lazy.IsValueCreated || lazy.Value != 7 || lazy.Value != 7 || sAsked != 1) return 6;
			let thing = scope Lazy<Thing>();
			thing.Value.mV++;
			if (thing.Value.mV != 4 || Thing.sMade != 1) return 7;
			let never = scope Lazy<Thing>(.None);
			if (never.IsValueCreated) return 8;
		}
		if (Thing.sMade != 1 || Thing.sGone != 1) return 9;

		let stream = scope StringStream("one\ntwo\n", .Copy);
		let reader = scope StreamReader(stream);
		s.Clear();
		reader.ReadLine(s).IgnoreError();
		s.Append('/');
		reader.ReadLine(s).IgnoreError();
		if (s != "one/two" || stream.Length != 8) return 10;
		stream.Position = 6;
		stream.Write((uint8)'0').IgnoreError();
		stream.Write((uint8)'0').IgnoreError();
		stream.Write((uint8)'0').IgnoreError();
		if (stream.Content != "one\ntw000") return 11;
		let own = scope StringStream();
		let writer = scope StreamWriter(own, .UTF8, 64);
		writer.Write("a{}b{}", 1, 2);
		writer.Flush();
		if (own.Content != "a1b2") return 12;

		s.Clear();
		s.Join("-", "a,b,c".Split(','));
		if (s != "a-b-c") return 13;
		let keys = scope Dictionary<String, int>() { ("x", 1), ("y", 2) };
		s.Clear();
		s.Join(", ", keys.Keys);
		if (s != "x, y") return 14;
		StringView[] views = scope .("a", "b");
		String[] texts = scope .("c", "d");
		s.Clear();
		s.Join("+", params views);
		s.Join("+", texts);
		s.Join("+", "e", "f");
		if (s != "a+bc+de+f") return 15;
		s.Clear();
		s.Concat("a", 1, 'b', " ", true, 2.5f);
		if (s != "a1b True2.5") return 16;
		if (Environment.OSVersion.Version.Major != 5 || Environment.OSVersion.Platform == .Win32NT) return 17;
		return 0;
	}
}
