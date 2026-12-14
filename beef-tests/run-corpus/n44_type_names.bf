// expect: 0
// N44: a type formats as its whole name, and so does an object that has no
// `ToString`, as upstream's; `GetName` is the name alone.
using System;
using System.Collections;

namespace Shop {
	class Item { public enum Kind { Big, Small } public class Part<T> { } }
	struct Price { public int mN; }
	interface ISold { }
}
enum Plain { A }

class Program {
	static void Add(String s, Type t) { s.AppendF("{}|", t); t.GetName(s); s.Append(' '); }
	static void Of<T>(String s, T t) { s.AppendF("{} ", typeof(T)); }

	static int Main() {
		let s = scope String();
		Add(s, typeof(Shop.Item)); Add(s, typeof(Shop.Item.Kind)); Add(s, typeof(Shop.Item.Part<Shop.Price>));
		Add(s, typeof(Shop.ISold)); Add(s, typeof(Plain)); Add(s, typeof(int)); Add(s, typeof(List<String>));
		if (s != "Shop.Item|Item Shop.Item.Kind|Kind Shop.Item.Part<Shop.Price>|Part Shop.ISold|ISold Plain|Plain int|int System.Collections.List<System.String>|List ") { Console.WriteLine(s); return 1; }
		s.Clear();
		Object o = scope Shop.Item();
		s.AppendF("{} {} {} {}", scope Shop.Item(), o, o.GetType(), Shop.Price());
		if (s != "Shop.Item Shop.Item Shop.Item Shop.Price") { Console.WriteLine(s); return 2; }
		s.Clear();
		Of(s, Shop.Item.Kind.Big); Of(s, scope Shop.Item()); Of(s, Shop.Price()); Of(s, (Shop.Price(), 1)); Of(s, scope Shop.Item[2]);
		if (s != "Shop.Item.Kind Shop.Item Shop.Price (Shop.Price, int) Shop.Item[] ") { Console.WriteLine(s); return 3; }
		return 0;
	}
}
