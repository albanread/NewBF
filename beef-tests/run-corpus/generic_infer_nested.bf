// expect: 0
// N21: a type parameter used as a type argument of a parameter's type is
// inferred from the argument's type, or from the generic base of the
// argument's class (`Method3(dicto)` with `Dicto : Dictionary<int, float>`,
// upstream Constraints.bf:178).
class Program {
	class Dicto : Dictionary<int, float> { }
	static int CountOf<K, V>(Dictionary<K, V> d) where K : IHashable { return d.Count + sizeof(V); }
	static T FirstOf<T>(List<T> l) { return l[0]; }
	public static int32 Main() {
		int bad = 0;
		Dicto dicto = scope .();
		dicto.Add(1, 2.5f);
		if (CountOf(dicto) != 5) { bad |= 1; }
		Dictionary<int, double> dd = scope .();
		if (CountOf(dd) != 8) { bad |= 2; }
		List<int16> l = scope .();
		l.Add(42);
		var f = FirstOf(l);
		if (f != 42) { bad |= 4; }
		return (int32)bad;
	}
}
