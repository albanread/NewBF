// expect: 42
class Column : Attribute { public this(int32 n) { } }
[Reflect, Column(42)]
class Row {
	public int32 mX;

	[Comptime, EmitGenerator]
	public static void Generate() {
		// Read the attribute's first scalar ctor arg at COMPILE TIME (bind a local,
		// R5). GetIntArg returns int64; bind to int so Append(int) renders decimal.
		AttributeInfo a = typeof(Row).GetCustomAttribute(0);
		int col = (int)a.GetIntArg(0);				   // 42 (the folded ctor arg)
		String s = new String("public int32 ColumnIndex() { return ");
		s.Append(col);								   // "42"
		s.Append("; }");
		Compiler.EmitTypeBody(s);
		delete s;
	}
}
class Program {
	public static int32 Main() {
		Row r = new Row();
		int32 v = r.ColumnIndex();					   // the EMITTED member returns 42
		delete r;
		return v;
	}
}
