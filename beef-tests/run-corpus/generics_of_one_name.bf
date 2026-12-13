// expect: 0
// N40: generic types that share a name, in two namespaces or inside two types,
// are two types.
using System;
using System.Collections;

namespace N1A { class Box<T> { public T mV; public int W() => 1; } } namespace N1B { class Box<T> { public T mV; public int W() => 2; } }
namespace P1 { class Program { public static int RunAll() { let a = scope N1A.Box<int>(); let b = scope N1B.Box<int>(); return a.W() * 10 + b.W() - 12; } } }
namespace N2A { struct Opt<T> { public T mV; public int W() => 1; } class Use { public static int Go() { let a = Opt<int>() { mV = 2 }; return a.W(); } } } namespace N2B { class Opt<T> { public int W() => 2; } class Use { public static int Go() { let a = scope Opt<int>(); return a.W(); } } }
namespace P2 { class Program { public static int RunAll() { return N2A.Use.Go() * 10 + N2B.Use.Go() - 12; } } }
namespace P3 { class X { public class Node<T> { public T mV; public int W() => 1; } public static int Go() { let n = scope Node<int>(); return n.W(); } } class Y { public class Node<T> { public int mQ; public T mV; public int W() => 2; } public static int Go() { let n = scope Node<int>(); n.mQ = 7; return n.W(); } } class Program { public static int RunAll() { let z = scope Y.Node<int>(); return X.Go() * 10 + Y.Go() - 12 + (z.W() - 2); } } }
namespace N4A { class Box<T> { public T mV; public static int sN = 3; public int W() => 1; } } namespace N4B { class Box<T> { public T mV; public static int sN = 4; public int W() => 2; } }
namespace P4 { class Program { public static int RunAll() { let a = scope N4A.Box<int>(); let b = scope N4B.Box<int>(); let s = typeof(N4A.Box<int>).GetName(.. scope .()); Console.WriteLine(s); N4A.Box<int8> q = null; return a.W() * 10 + b.W() - 12 + N4A.Box<int>.sN - N4B.Box<int>.sN + 1; } } }
namespace N5A { struct Opt<T> { public T mV; public int W() => 1; } class Use { public static int Go() { let a = Opt<int>() { mV = 2 }; return a.W(); } } } namespace N5B { class Opt<T> { public int W() => 2; } class Use { public static int Go() { let a = scope Opt<int>(); return a.W(); } } }
namespace P5 { class Program { public static int RunAll() { return N5A.Use.Go() * 10 + N5B.Use.Go() - 12; } } }
namespace P6 { class La { class Node<T> { public T mV; public Node<T> mNext ~ delete _; } Node<int> mHead ~ delete _; public void Add(int v) { let n = new Node<int>(); n.mV = v; n.mNext = mHead; mHead = n; } public int Sum() { int s = 0; Node<int> n = mHead; while (n != null) { s += n.mV; n = n.mNext; } return s; } } class Tree { class Node<T> where T : IHashable { public int mH; public T mV; public List<Node<T>> mKids = new .() ~ DeleteContainerAndItems!(_); public this(T v) { mV = v; } } Node<int> mRoot = new .(1) ~ delete _; public int Go() { mRoot.mKids.Add(new Node<int>(4)); mRoot.mKids.Add(new .(5)); int t = mRoot.mV; for (let k in mRoot.mKids) t += k.mV; return t; } } class Node { public int mQ = 6; } class Program { public static int RunAll() { let l = scope La(); l.Add(3); l.Add(4); let t = scope Tree(); let n = scope Node(); return l.Sum() - 7 + t.Go() - 10 + n.mQ - 6; } } }
namespace P7 { interface IV { int V { get; } } class G1 { public class P<T> : IV { public T mT; public int V => 1; } } class G2 : G1 { public int Go() { let p = scope P<int>(); return p.V; } } class G3 { public class P<T> : G1.P<T>, IV { public int V => 3; } public int Go() { let p = scope P<int>(); IV v = p; return v.V + ((G1.P<int>)p).mT; } } class Program { public static int RunAll() { let a = scope G2(); let b = scope G3(); return a.Go() + b.Go() - 4; } } }

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) return 1;
		if (P2.Program.RunAll() != 0) return 2;
		if (P3.Program.RunAll() != 0) return 3;
		if (P4.Program.RunAll() != 0) return 4;
		if (P5.Program.RunAll() != 0) return 5;
		if (P6.Program.RunAll() != 0) return 6;
		if (P7.Program.RunAll() != 0) return 7;
		return 0;
	}
}
