// expect: 42
// N42: new:ScopedAlloc! T(), and mixins of one's own that give the room.
using System; using System.Collections;
class X { public int mV; public int[20] mBig; public this(int v) { mV = v; } public ~this() { Seen.Add(scope $"~X{mV} "); } }
class Small { public int8 mV = 3; public ~this() { Seen.Add("~Small "); } }
struct Pair { public int a = 4; public int b; public this(int x) { b = x; } }
class Arena
{
    public int mUsed;
    // `new:arena T()` asks this mixin for the room.
    public mixin Alloc<T>(int size, int align)
    {
        mUsed += size;
        void* data = new [Align(16)] uint8[size]* (?);
        defer:mixin delete data;
        if (typeof(T).IsObject) defer:mixin delete:null Internal.UnsafeCastToObject(data);
        data
    }
}
class Holder { Arena mArena = new .() ~ delete _; public int Two() { let a = new:mArena Small(); let b = new:mArena int32[3]*(1, 2, 3); return a.mV + b[2]; } public bool Used => mArena.mUsed >= 12; }
class Program
{
    static mixin Plain(int size, int align) { void* p = new uint8[size]*; defer:mixin delete p; p }
    static mixin Named<T>(int size, int align) { Seen.Add(scope $"[{typeof(T)}] "); void* p = new uint8[size]*; defer:mixin delete p; p }
    static int Sum(int n)
    {
        int* p = new:ScopedAlloc! int[n]*;
        for (int i < n) p[i] = i;
        int s = 0;
        for (int i < n) s += p[i];
        return s;
    }
    static T Made<T>() where T : new, class { let t = new:ScopedAlloc! T(); Seen.Add(scope $"{typeof(T)} "); return null; }
    public static int Main()
    {
        { let x = new:ScopedAlloc! X(5); Seen.Add(scope $"{x.mV} {x.mBig[19]} "); }
        { Small x = new:ScopedAlloc! .(); Seen.Add(scope $"{x.mV} "); }
        Seen.Line("after");
        for (int i < 3) { let x = new:ScopedAlloc! X(i); Seen.Add(scope $"{x.mV} "); }
        Seen.Line(scope $"{Sum(10)} {Sum(1000)}");
        uint8* q = new:ScopedAllocZero! uint8[4]*;
        let s = new:ScopedAlloc! Pair(8);
        let list = new:ScopedAlloc! List<int>(3) { 1, 2, 3 };
        String text = new:ScopedAlloc! .("abc");
        Seen.Line(scope $"{q[3]} {s.a + s.b} {list.Count} {text}");
        {
            let arena = scope Arena();
            X x = new:arena .(6);
            Small y = new:arena Small();
            Seen.Add(scope $"{x.mV} {y.mV} {arena.mUsed > 160} ");
        }
        Seen.Line();
        int32* p = new:Plain! int32[5]*; p[4] = 7;
        Pair* n = new:Named! Pair(1); int16* m = new:Named! int16[3]*(7, 8, 9);
        Seen.Line(scope $"{p[4]} {n.b} {m[2]}");
        Made<Small>();
        let holder = scope Holder(); Seen.Line(scope $"{holder.Two()} {holder.Used}");
        return Seen.Done(
            "5 0 ~X5 3 ~Small after\n" +
            "0 ~X0 1 ~X1 2 ~X2 45 499500\n" +
            "0 12 3 abc\n" +
            "6 3 True ~Small ~X6 \n" +
            "[Pair] [int16*] 7 1 9\n" +
            "Small ~Small ~Small 6 True\n");
    }
}

/// Keeps the lines written, and at the end compares them with what they should be.
static class Seen {
    static String sText = new String() ~ delete _;
    public static void Line(StringView s) { sText.Append(s); sText.Append('\n'); }
    public static void Line() { sText.Append('\n'); }
    public static void Add(StringView s) { sText.Append(s); }
    public static void Line(int n) { sText.AppendF("{}\n", n); }
    public static int Done(StringView want) {
        if (sText == want) return 42;
        Console.WriteLine("got:");
        Console.WriteLine(sText);
        return 1;
    }
}
