// expect: 42
// N46: LinkedList<T>, BinaryHeap<T> and Comparison<T>.
using System;
using System.Collections;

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

class Program {
	static void Show(LinkedList<int> l) {
		String s = scope .();
		for (let v in l) s.AppendF("{} ", v);
		s.AppendF("/ {}", l.Count);
		Out.Line(s);
	}
	static int32 Main() {
		let l = scope LinkedList<int>();
		l.AddLast(2);
		let three = l.AddLast(3);
		l.AddFirst(1);
		l.AddAfter(three, 5);
		l.AddBefore(three, 9);
		Show(l);
		Out.LineF("{} {} {}", l.First.Value, l.Last.Value, l.Contains(9));
		Out.Line(l.Remove(9));
		Out.Line(l.Remove(9));
		l.RemoveFirst();
		l.RemoveLast();
		Show(l);
		l.AddLast(three.Value);
		Out.Line(l.Find(3) == three);
		Out.Line(l.FindLast(3) == three);
		Out.Line(three.Next.Value);
		Out.Line(three.Next.Next == null);
		Out.Line(l.First.Previous == null);
		int[3] arr = .();
		l.CopyTo(.(&arr, 3));
		Out.LineF("{} {} {}", arr[0], arr[1], arr[2]);
		three.Value = 33;
		for (var n = l.First; n != null; n = n.Next) Out.PutF("{} ", n.Value);
		Out.End();
		l.Clear();
		Show(l);
		let names = scope LinkedList<String>();
		names.AddLast("b"); names.AddFirst("a");
		names.AddLast((String)null);
		Out.Line(names.Find("b").Previous.Value);
		Out.Line(names.Find(null) == names.Last);
		names.AddLast(new LinkedListNode<String>("z"));
		Out.Line(names.Last.Value);

		let h = scope BinaryHeap<int>(new (a, b) => a <=> b);
		int[?] vs = .(5, 1, 8, 3, 9, 2, 7);
		for (let v in vs) h.Add(v);
		Out.LineF("{} {}", h.Size, h.Peek());
		while (h.Size > 0) Out.PutF("{} ", h.Pop());
		Out.End();
		Comparison<int> back = scope (a, b) => b <=> a;
		Out.Line(back(1, 2));
		let list = scope List<int>() { 3, 1, 2 };
		list.Sort(back);
		Out.LineF("{} {} {}", list[0], list[1], list[2]);
		return Out.Is(
		"1 2 9 3 5 / 5\n" +
		"1 5 True\n" +
		"True\n" +
		"False\n" +
		"2 3 / 2\n" +
		"True\n" +
		"False\n" +
		"3\n" +
		"True\n" +
		"True\n" +
		"2 3 3\n" +
		"2 33 3 \n" +
		"/ 0\n" +
		"a\n" +
		"True\n" +
		"z\n" +
		"7 9\n" +
		"9 8 7 5 3 2 1 \n" +
		"1\n" +
		"3 2 1\n") ? 42 : 1;
	}
}
