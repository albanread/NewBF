// expect: 42
// N45: a pointer in an `Object` or an interface is a box that holds the
// pointer: an interface of the struct it points to acts on that struct, its
// hash is the address, and a cast gives the pointer back.
using System;

interface ICounts { int Next() mut; }
struct Counter : ICounts { public int mA = 100; public int Next() mut { mA += 1000; return mA; } }
struct Named : Counter, IHashable { public int mB = 200; public int GetHashCode() { return mB; } }

class Program
{
    static int sBad = 0;
    static void Check(bool ok, int line = Compiler.CallerLineNum)
    {
        if (!ok) { Console.WriteLine("line {}", line); sBad++; }
    }
    static int NextOf<T>(mut T val) where T : ICounts { return val.Next(); }
    static int HashOf(IHashable h) => h.GetHashCode();
    static bool Is(Object o, Type t) => o.GetType() == t;

    static int Main()
    {
        int a = 5;
        int* p = &a;
        Object o = p;
        int* q = (int*)o;
        *q = 6;
        Check(a == 6 && p == q);
        Check(Is(o, typeof(int*)) && Is(p, typeof(int*)) && !Is(o, typeof(int)));
        void* v = p;
        Check(Is(v, typeof(void*)));
        String s = scope .();
        o.ToString(s);
        Check(s.StartsWith("(int*)0x"));

        Counter* c = scope .();
        Object oc = c;
        ICounts ic = (ICounts)oc;
        Check(NextOf(mut c) == 1100);
        Check(ic.Next() == 2100);
        Check(NextOf(ic) == 3100);
        Check(c.mA == 3100);
        Check(Is(oc, typeof(Counter*)));

        Named* n = scope .();
        ic = n;
        Check(ic.Next() == 1100 && n.mA == 1100);
        IHashable h = n;
        Check(h.GetHashCode() == (int)(void*)n);
        Check(HashOf(c) == (int)(void*)c);
        Check(HashOf(*n) == 200);

        Object made = new box p;
        Check((int*)made == p);
        delete made;
        return sBad == 0 ? 42 : 1;
    }
}
