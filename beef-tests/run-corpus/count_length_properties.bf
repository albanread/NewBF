// expect: 3322
// N7: upstream's List.Count and String.Length properties beside NewBF's methods.
class Program {
	public static int32 Main() {
		let l = scope List<int32>();
		l.Add(1); l.Add(2);
		String s = scope String("abc");
		return (int32)(l.Count * 10 + l.Count() + s.Length * 100 + s.Length() * 1000);
	}
}
