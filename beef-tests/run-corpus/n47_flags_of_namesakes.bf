// expect: 33
// N47: an enum two of whose namesakes are nested in other classes: HasFlag of a parameter.
using System;
class Dlg {
	protected class Page { public enum Flags { None = 0, S = 1, R = 2 } public Flags mFlags; }
	protected class Entry { public enum Flags { None = 0, File = 1, Folder = 2, Percent = 4 } public Flags mFlags; }
	class Attr { public enum Flags { None, X } public Flags mFlags; }
	int Setup(int n, Entry.Flags flags = .None, Page.Flags pf = .None) {
		int r = 0;
		if ((flags.HasFlag(.File)) || (flags.HasFlag(.Folder))) r += 1;
		if (pf.HasFlag(.R)) r += 2;
		return r;
	}
	public int Go() { let e = scope Entry(); e.mFlags = .Percent; let p = scope Page(); p.mFlags = .S; int r = 0;
		if (e.mFlags.HasFlag(.Percent)) r += 10;
		if (p.mFlags.HasFlag(.S)) r += 20;
		return r + Setup(1, .Folder) + Setup(2, .None, .R); }
}
class Program { public static int32 Main() { let a = scope Dlg(); return (int32)a.Go(); } }
