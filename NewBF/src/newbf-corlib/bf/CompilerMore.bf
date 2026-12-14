// NewBF corlib — more of System.Compiler (N46), after upstream's Compiler.bf
// (Copyright (c) 2019 BeefyTech LLC, MIT). Left out of a program that names
// none of it.
extension Compiler {
	// (The compiler sets it where it runs a method itself.)
	static bool sAtCompile;

	// Whether this runs while the program is compiled.
	public static bool IsComptime { get { return Compiler.sAtCompile; } }
	// (Upstream's is false only while its editor looks at a program.)
	public static bool IsBuilding { get { return true; } }

	// What is plain to be false where the program is compiled is an error
	// there; the rest stops the program when it runs.
	public static void Assert(bool cond) { if (!cond) { Runtime.FatalError("Assert failed"); } }
	public static void Assert(bool cond, String message) { if (!cond) { Runtime.FatalError(message); } }
}
