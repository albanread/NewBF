// expect: 42
// N47: names with the letters of any language, as upstream takes them.
using System;
namespace Straße.Öl;

interface IForm { int Fläche { get; } }
enum Größe { case Klein; case Groß(int höhe); }

class Viereck : IForm {
	public int mBreite;
	public this(int breite) { mBreite = breite; }
	public int Fläche { get { return mBreite * mBreite; } }
}

class Program {
	static int Δ(int x, int y) { return x - y; }
	static mixin Дважды(var x) { x * 2 }
	static Té Même<Té>(Té a) { return a; }
	public static int32 Main() {
		let größe = scope Viereck(3);
		int naïve = größe.Fläche;
		if (naïve != 9) { return 1; }
		if (Δ(5, 3) != 2 || Дважды!(naïve) != 18 || Même(naïve) != 9) { return 2; }
		Größe g = .Groß(7);
		if (!(g case .Groß(let höhe)) || höhe != 7) { return 3; }
		delegate int(int) λ = scope (每) => 每 + naïve;
		if (λ(1) != 10) { return 4; }
		String s = scope $"{naïve}é{größe.mBreite}";
		if (s != "9é3") { return 5; }
		int é = 4;
		if (é != 4) { return 6; }
		IForm f = größe;
		return (int32)(f.Fläche + 33);
	}
}
