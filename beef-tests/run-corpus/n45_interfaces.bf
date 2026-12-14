// expect: 42
// N45: what an interface declares beside its ordinary methods: generic methods
// (each class's own, or the interface's body), static methods with bodies, and
// a bare name in an interface inside a class that has the same name.
using System;

class Part { public int mN = 5; }
class Wheel : Part { public this() { mN = 7; } }

interface IHolds
{
    T Get<T>() where T : Part, new, class;
    int Size<T>(T v) { return 100; }
    static int Twice(int n) { return n * 2; }
    static int Kind() { return 1; }
}
interface ICar : IHolds { int Wheels { get { let w = Get<Wheel>(); defer delete w; return w.mN; } } }

class Car : ICar
{
    public T Get<T>() where T : Part, new, class { let p = new T(); p.mN += 10; return p; }
}
class Van : Car, ICar { public int Size<T>(T v) { return 200; } }
struct Toy : IHolds
{
    public int mA;
    public this(int a) { mA = a; }
    public T Get<T>() where T : Part, new, class { let p = new T(); p.mN = mA; return p; }
    public int Size<T>(T v) { return mA; }
}

interface IAdds<T>
{
    T Base();
    int Add<T2>(T a, T2 b) where int : operator T + T2 { return a + b; }
}
class Adds : IAdds<int16> { public int16 Base() { return 1; } }

class Outer
{
    static int GetVal<T>() { return 9; }
    interface IVal<T> { T GetVal(); }
    extension IVal<T> { T GetMore() { return GetVal(); } }
    class Val : IVal<int> { public int GetVal() { return 4; } }
    public static int Run() { let v = scope Val(); IVal<int> i = v; return i.GetMore() + GetVal<int>(); }
}

// A body that an extension, or another interface of the class, gives.
interface ILess<T> { T GetVal(); T GetMore(int n); }
extension ILess<T> { T GetMore(int n) { return GetVal(); } }
class Less : ILess<int> { public int GetVal() { return 4; } }
interface IB { int One(); int P { get; } }
interface IC : IB { int One() { return 30; } int P { get { return One() + 1; } } }
class Both : IC, IB { }

class Program
{
    static int sBad = 0;
    static void Check(int got, int want, int line = Compiler.CallerLineNum)
    {
        if (got != want) { Console.WriteLine("{}: {} for {}", line, got, want); sBad++; }
    }
    static int WheelsOf<T>(T v) where T : ICar { return v.Wheels; }
    static int PartOf(IHolds h) { let p = h.Get<Part>(); defer delete p; return p.mN; }
    static int AddOn<T>(T v) where T : IAdds<int16> { return v.Add((int16)23, (int8)100); }
    static int TwiceOf<T>(int n) where T : IHolds { return T.Twice(n) + T.Kind(); }

    static int Main()
    {
        let car = scope Car();
        let van = scope Van();
        Check(WheelsOf(car), 17);
        Check(PartOf(car), 15);
        Check(PartOf(van), 15);
        IHolds h = car;
        Check(h.Size(1), 100);
        Check(h.Size("a"), 100);
        h = van;
        Check(h.Size(1), 200);
        h = scope box Toy(33);
        Check(h.Size(1), 33);
        Check(PartOf(h), 33);
        Check(AddOn(scope Adds()), 123);
        Check(TwiceOf<Car>(4), 9);
        Check(IHolds.Twice(6), 12);
        Check(Outer.Run(), 13);
        ILess<int> less = scope Less();
        Check(less.GetMore(3), 4);
        IB b = scope Both();
        Check(b.One() + b.P, 61);
        return sBad == 0 ? 42 : 1;
    }
}
