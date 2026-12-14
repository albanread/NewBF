// expect: 42
// N43: more of System.IO, and its errors as upstream's.
using System;
using System.IO;
using System.Collections;

class Program
{
	static int Main()
	{
		int bad = 0;
		void Want(bool ok, int line = Compiler.CallerLineNum) { if (!ok) { Console.WriteLine("line {}", line); bad++; } }
		String temp = scope .();
		Path.GetTempPath(temp);
		String name = scope .();
		Want(Path.GetTempFileName(name) case .Ok);
		Want(File.Exists(name) && name.StartsWith(temp));
		File.Delete(name).IgnoreError();
		String dir = scope .(name);
		Path.Combine(dir, "one", "two");
		Want(Directory.CreateDirectory(dir) case .Ok);
		String a = scope .(), b = scope .();
		Path.Combine(a, dir, "a.txt"); Path.Combine(b, dir, "b.txt");

		let lines = scope List<String>() { "one", "two", "" };
		Want(File.WriteAllLines(a, lines) case .Ok);
		Want(File.WriteAllText(a, "x\r\nlast", true) case .Ok);
		Want(File.Copy(a, b) case .Ok); Want(File.Copy(a, b, false) case .Err);
		Want(File.Delete(a) case .Ok); Want(!File.Exists(a)); Want(File.Move(b, a) case .Ok); Want(!File.Exists(b));
		Want(File.Move(b, a) case .Err(.OpenError(.NotFound)));

		let sr = scope StreamReader();
		Want(sr.Open(b) case .Err(.NotFound)); Want(sr.Open(a) case .Ok);
		String all = scope .();
		for (let l in sr.Lines) all.AppendF("[{}]", l.Value);
		Want(all == "[one][two][][x][last]");
		let bytes = scope List<uint8>();
		Want(File.ReadAll(a, bytes) case .Ok); Want(bytes.Count == 16);
		Want(File.WriteAll(b, bytes) case .Ok);
		let fs = scope FileStream();
		Want(fs.Open(b) case .Ok); Want(fs.Length == 16);
		fs.Close().IgnoreError();
		let over = scope StreamReader(fs);
		Want(fs.Open(b) case .Ok);
		String line = scope .();
		Want(over.Peek() case .Ok('o')); Want(over.ReadLine(line) case .Ok); Want(line == "one");
		fs.Close().IgnoreError();

		String rel = scope .();
		Path.GetRelativePath("/a/b/c/d.txt", "/a/x/y", rel); Want(rel == "../../b/c/d.txt");
		Path.GetRelativePath("/a/b/c/d.txt", "/a/b", rel); Want(rel == "c/d.txt");
		let age = DateTime.UtcNow - File.GetLastWriteTimeUtc(a).Value;
		Want(Math.Abs(age.TotalSeconds) < 600);
		Want(Directory.DelTree(name) case .Ok); Want(!Directory.Exists(name));
		return bad == 0 ? 42 : 1;
	}
}
