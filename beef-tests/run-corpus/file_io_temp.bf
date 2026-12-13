// expect: 0
// N7: System.IO on the host OS — a temp directory, WriteAllText /
// ReadAllText / Exists / Delete, StreamWriter / StreamReader line by line,
// Directory.GetFiles. Returns the number of failed checks.
using System.IO;
class Program {
	static int32 sBad = 0;
	static void Expect(bool ok, int32 code) {
		if (!ok) {
			Console.WriteLine("io check {0} failed", code);
			sBad += 1;
		}
	}
	public static int32 Main() {
		String dir = scope String();
		Path.GetTempPath(dir);
		dir.AppendF("newbf_io_{0}", Environment.GetProcessId());
		Expect(Directory.CreateDirectory(dir) case .Ok, 1);
		Expect(Directory.Exists(dir), 2);

		String a = scope String();
		a.AppendF("{0}/a.txt", dir);
		String text = scope String("first line\nsecond\r\nthird");
		Expect(File.WriteAllText(a, text) case .Ok, 3);
		Expect(File.Exists(a) && !File.Exists(dir), 4);
		String back = scope String();
		Expect(File.ReadAllText(a, back) case .Ok, 5);
		Expect(back.Equals(text), 6);
		File.WriteAllText(a, scope String("\nfourth"), true);
		back.Clear();
		File.ReadAllText(a, back);
		Expect(back.Length == text.Length + 7, 7);

		String b = scope String();
		b.AppendF("{0}/b.txt", dir);
		let w = scope StreamWriter();
		Expect(w.Create(b) case .Ok, 8);
		for (int32 i = 1; i <= 3; i++) { w.WriteLine("row {0} = {1:X2}", i, i * 10); }
		w.Write(scope String("tail"));
		w.Close();

		let r = scope StreamReader();
		Expect(r.Open(b) case .Ok, 9);
		String line = scope String();
		int32 n = 0;
		String all = scope String();
		while (r.ReadLine(line) case .Ok) {
			n += 1;
			all.Append(line);
			all.Append('|');
			line.Clear();
		}
		r.Close();
		Expect(n == 4, 10);
		Expect(all.Equals("row 1 = 0A|row 2 = 14|row 3 = 1E|tail|"), 11);

		let files = scope List<String>();
		Expect(Directory.GetFiles(dir, files) case .Ok, 12);
		Expect(files.Count == 2, 13);
		int32 seen = 0;
		for (let f in files) {
			if (f.EndsWith("/a.txt")) { seen += 1; }
			if (f.EndsWith("/b.txt")) { seen += 10; }
			delete f;
		}
		Expect(seen == 11, 14);

		Expect(File.Delete(a) case .Ok, 15);
		Expect(!File.Exists(a), 16);
		// (N43: as upstream, a file that is not there is as good as deleted.)
		Expect(File.Delete(a) case .Ok, 17);
		String missing = scope String();
		Expect(File.ReadAllText(a, missing) case .Err(.OpenError(.NotFound)), 18);
		Expect(File.ReadAllText(a, missing) case .Err, 19);
		File.Delete(b);
		Expect(Directory.Delete(dir) case .Ok, 20);
		Expect(!Directory.Exists(dir), 21);
		return sBad;
	}
}
