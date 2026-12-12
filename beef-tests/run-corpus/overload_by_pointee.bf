// expect: 0
// N38: overloads that differ only in what a `ref`, a pointer or an array
// points at. NewBF took the first one whatever the argument was, and wrote an
// int into a float.
using System;
using System.Collections;

enum Shade { Light, Dark }

class Settings
{
	public float mScale = 1;
	public int32 mSmall = 1;
	public int mLarge = 1;
	public static bool sOn;
	public float[4] mFour;
}

class Reader
{
	public static String sLog = new String() ~ delete _;

	public void Get(StringView name, ref bool v) { v = true; sLog.Append('b'); }
	public void Get(StringView name, ref int32 v) { v = 5; sLog.Append('i'); }
	public void Get(StringView name, ref float v) { v = 5.5f; sLog.Append('f'); }
	public void Get(StringView name, ref int v) { v = 7; sLog.Append('l'); }
	public void Get<T>(StringView name, ref T v) where T : enum { sLog.Append('g'); }

	public static void Read(int32* p) { sLog.Append('I'); }
	public static void Read(float* p) { sLog.Append('F'); }
	public static void Read(int32[] p) { sLog.Append('A'); }
	public static void Read(float[] p) { sLog.Append('B'); }

	public virtual int Slot(out int32 v) { v = 1; return 1; }
	public virtual int Slot(out float v) { v = 1; return 2; }
}

class Other : Reader
{
	public override int Slot(out float v) { v = 2; return 20; }
}

class Source
{
	public int mWhich;
	public this(int32* p) { mWhich = 1; }
	public this(float* p) { mWhich = 2; }
}

class Program
{
	Settings mSettings = new Settings() ~ delete _;

	void Fields(Reader r)
	{
		r.Get("a", ref mSettings.mScale);
		r.Get("a", ref mSettings.mSmall);
		r.Get("a", ref mSettings.mLarge);
		r.Get("a", ref Settings.sOn);
		r.Get("a", ref mSettings.mFour[2]);
	}

	static int32 Main()
	{
		let r = scope Reader();
		let p = scope Program();
		p.Fields(r);
		if (Reader.sLog != "filbf") return 1;
		if (p.mSettings.mScale != 5.5f || p.mSettings.mSmall != 5 || p.mSettings.mLarge != 7) return 2;
		if (!Settings.sOn || p.mSettings.mFour[2] != 5.5f) return 3;

		Reader.sLog.Clear();
		float f = 0; int32 i = 0; int l = 0; bool b = false; Shade s = .Dark;
		r.Get("a", ref f); r.Get("a", ref i); r.Get("a", ref l); r.Get("a", ref b);
		r.Get("a", ref s);
		if (Reader.sLog != "filbg") return 4;

		Reader.sLog.Clear();
		float* pf = &f;
		int32[] ai = scope int32[2];
		float[] af = scope float[2];
		Reader.Read(&f); Reader.Read(&i); Reader.Read(pf); Reader.Read((int32*)pf);
		Reader.Read(ai); Reader.Read(af);
		if (Reader.sLog != "FIFIAB") return 5;

		Reader o = scope Other();
		if (o.Slot(out i) != 1 || o.Slot(out f) != 20 || f != 2) return 6;
		if (scope Source(&i).mWhich != 1 || scope Source(&f).mWhich != 2) return 7;
		return 0;
	}
}
