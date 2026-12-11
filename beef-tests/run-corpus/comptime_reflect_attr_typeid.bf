// expect: 1
class Marker : Attribute { public this() { } }
[Reflect, Marker]
class Job {
	public int32 mX;

	[Comptime, EmitGenerator]
	public static void Generate() {
		// Reflect the FIRST attribute's dense type-id at COMPILE TIME (bind a
		// local, R5 — never chain off the by-value AttributeInfo rvalue).
		AttributeInfo a = typeof(Job).GetCustomAttribute(0);
		int id = a.GetTypeId();						  // Marker's dense type-id (int32 → int)
		// Emit a member returning 1 iff that id equals Marker's id at runtime.
		// GetTypeId() returns int32 and `id` is rendered as a small dense decimal,
		// so the emitted `int32 == <literal>` compares in i32 range (dense ids are
		// small — NOT a general int64 pattern).
		String s = new String(
			"public bool HasMarker() { AttributeInfo a = typeof(Job).GetCustomAttribute(0); return a.GetTypeId() == ");
		s.Append(id);									// the compile-time-read id
		s.Append("; }");
		Compiler.EmitTypeBody(s);
		delete s;
	}
}
class Program {
	public static int32 Main() {
		Job j = new Job();
		bool ok = j.HasMarker();						 // EMITTED: first attr IS Marker
		delete j;
		return ok ? 1 : 0;
	}
}
