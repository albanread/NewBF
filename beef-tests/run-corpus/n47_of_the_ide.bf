// expect: 42
// N47: what upstream's IDE asks of Path, Directory, String, Dictionary,
// HashSet and Queue, and the `Result` of AppendF and of Console.Error.
using System; using System.IO; using System.Collections;
class Program {
	static int sBad;
	static void Is(bool ok, int line = Compiler.CallerLineNum) { if (!ok) { sBad++; Console.Error.WriteLine("line {}", line).IgnoreError(); } }
	static Result<void> Tell(String to, int n) { if (to.AppendF("<{}>", n) case .Err) return .Err; return .Ok; }
	public static int32 Main() {
		bool fold = !Environment.IsFileSystemCaseSensitive;
		Is(Path.Equals("/a/b", "/a/b")); Is(!Path.Equals("/a/b", "/a/c")); Is(Path.Equals("/A/b", "/a/B") == fold);
		Is(Path.Equals("/a//x/../b/", "/a/./b", .Lenient)); Is(!Path.Equals("a/b", "/a/b", .Lenient)); Is(Path.Equals("/../a", "/a", .Lenient));
		Is(Path.WildcareCompare("mississippi", "*sip*")); Is(Path.WildcareCompare("a.txt", "*.txt")); Is(!Path.WildcareCompare("a.txt", "*.bf"));
		let dir = scope String(); Path.GetTempPath(dir); dir.Append("newbf_n47_paths"); if (Directory.Exists(dir)) Directory.DelTree(dir);
		Directory.CreateDirectory(dir).IgnoreError();
		for (let n in StringView[?]("a.txt", "b.bf", "c.txt")) File.WriteAllText(scope $"{dir}/{n}", n).IgnoreError();
		Directory.CreateDirectory(scope $"{dir}/d.txt").IgnoreError();
		int n = 0; for (let e in Directory.EnumerateFiles(dir, "*.txt")) n++; Is(n == 2);
		n = 0; for (let e in Directory.Enumerate(scope $"{dir}/*.txt", .Files | .Directories)) n++; Is(n == 3);
		n = 0; for (let e in Directory.Enumerate(scope $"{dir}/?.bf", .Files)) n++; Is(n == 1);
		n = 0; for (let e in Directory.EnumerateDirectories(dir, "*")) n++; Is(n == 1);
		Directory.DelTree(dir).IgnoreError(); Is(!Directory.Exists(dir));
		String s = scope .("one/two/three"); Is(s.LastIndexOf('/', 6) == 3); Is(StringView(s).LastIndexOf('/', s.Length - 1) == 7);
		Is(!s.HasMultibyteChars); Is(scope String("caf\u{E9}").HasMultibyteChars);
		Is(String.Compare("xabc", 1, "ABCD", 0, 3, true) == 0); Is(String.Compare("abc", 0, "abd", 0, 3, false) < 0); Is(String.Compare(s.Ptr, 3, "one".Ptr, 3, false) == 0);
		Dictionary<String, int> d = scope .();
		if (d.TryAdd("k") case .Added(let keyPtr, let valuePtr)) { *keyPtr = "k"; *valuePtr = 7; } else Is(false);
		if (d.TryAdd("k") case .Exists(let k, let v)) Is(*v == 7); else Is(false);
		bool added = d.TryAdd("j") case .Added(let jk, let jv); Is(added); *jk = "j"; *jv = 1; Is(d["j"] == 1 && d.Count == 2);
		HashSet<String> h = scope .(); StringView w = "word";
		if (h.TryAddAlt(w, var entryPtr)) *entryPtr = new String(w); Is(h.Count == 1); Is(!h.TryAddAlt(w, var again)); Is(*again == "word"); h.ClearAndDelete(); Is(h.Count == 0);
		Queue<String> q = scope .(); q.Add(new String("a")); q.Add(new String("b")); q.ClearAndDeleteItems(); Is(q.Count == 0);
		let t = scope String(); Is(Tell(t, 5) case .Ok); Is(t == "<5>");
		return (int32)(42 + sBad);
	}
}
