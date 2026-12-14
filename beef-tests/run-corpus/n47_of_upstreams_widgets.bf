// expect: 15
// N47: flags asked of a field of a field, and nullable structs.
using System;
using System.Collections;
class Win
{
	public enum Flags { Border = 1, Tooltip = 0x10, Quit = 0x20, Both = Border | Quit }
	public Flags mWindowFlags = .Border | .Tooltip;
}
enum MouseFlag { Left = 1, Right = 2, Kbd = 4 }
struct Vec { public float x, y; public this(float a, float b) { x = a; y = b; } public Vec Intersection(Vec o) => Vec(Math.Min(x, o.x), Math.Min(y, o.y)); public void Ends(out float a, out float b) { a = x; b = y; } }
class Widget { public MouseFlag mMouseFlags = .Kbd; public Win mWin = new Win() ~ delete _; }
class Program
{
	static Nullable<Vec> sSaved;
	static Vec?[4] sStack;
	static Vec? sClip;
	static int Take(Nullable<Vec> v) => v.HasValue ? 1 : 0;
	static int Take2(Nullable<Vec> v, int n) { return Take(v) + n; }
	public static int32 Main()
	{
		Widget w = scope Widget();
		int r = 0;
		if (w.mWin.mWindowFlags.HasFlag(.Tooltip)) r += 1;
		if (w.mMouseFlags.HasFlag(MouseFlag.Kbd)) r += 2;
		r += Take2(null, 4);
		sClip = Vec(1, 2);
		sStack[1] = sClip.Value.Intersection(Vec(0, 5));
		sStack[2] = null;
		Vec c = sClip.GetValueOrDefault();
		sClip.Value.Ends(var a, var b);
		sClip = null;
		if (sClip == null && c.x == 1 && b == 2 && a == 1 && sStack[1].Value.x == 0) r += 8;
		return (int32)r;
	}
}
