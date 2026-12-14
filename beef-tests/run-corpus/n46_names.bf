// expect: 42
// N46: a mixin within a method that names members of the type; a lambda that
// calls a method of the type where another type has a generic one of that name;
// a struct of an unknown interface written out; a delegate beside an interface.
using System;
using System.Collections;
using System.Threading;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

static class G {
	public static T Add<T>(T a, T b) where T : operator T + T { return a + b; }
}
class Holder {
	int mN = 4;
	int Twice(int n) { return n * 2 + mN; }
	public int Go() {
		mixin GET(int at) { Twice(at) + mN }
		return GET!(3) + GET!(10);
	}
}
struct Key : IHashable {
	public int mId;
	public this(int id) { mId = id; }
	public int GetHashCode() { return mId; }
	public override void ToString(String s) { s.AppendF("key {}", mId); }
}
class Program {
	static int32 sSum;
	static void Add() { Interlocked.Add(ref sSum, 5); }
	static Key Make(int n) { return .(n); }
	static int32 Main() {
		Out.Line((scope Holder()).Go());
		Out.Line(Make(9));
		delegate void() d = scope () => { Add(); };
		d();
		Out.LineF("{} {}", sSum, G.Add(2, 3));
		for (int i < 4) ThreadPool.QueueUserWorkItem(new => Add);
		for (int i < 4) ThreadPool.QueueUserWorkItem(new () => { Add(); });
		while (Interlocked.Load(ref sSum) < 45) Thread.Sleep(1);
		Out.Line(sSum);
		return Out.Is(
		"42\n" +
		"key 9\n" +
		"5 5\n" +
		"45\n") ? 42 : 1;
	}
}
