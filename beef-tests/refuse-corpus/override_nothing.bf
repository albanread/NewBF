using System;

// An `override` that no class above has a member of that name for: upstream
// refuses it ("No suitable method found to override"). Taken as a new method,
// a slip in the name compiled and was never called in the base's place.
class Shape
{
	public virtual void Draw() {}
	public virtual float Area => 0;
}
class Circle : Shape
{
	public override void Draw() {}
	public override float Area => 3;
	public override void Drw() {} // refuse: `Drw` is `override`, but no class that `Circle` derives from has a `Drw` to override
	public override void ToString(String s) { s.Append("circle"); }
}
class Ring : Circle
{
	public override void Draw() { base.Draw(); }
	public override void Fill() {} // refuse: `Fill` is `override`, but no class that `Ring` derives from has a `Fill` to override
}
// (Every class derives from Object, which is not written.)
class Plain
{
	public override void ToString(String s) { s.Append("plain"); }
	public override int GetHashCode() => 1;
}
abstract class Base
{
	public abstract void Go();
}
class Goes : Base
{
	public override void Go() {}
}

class Program
{
	public static void Main()
	{
		Shape s = scope Ring();
		s.Draw();
		Console.WriteLine(scope Plain());
		scope Goes().Go();
	}
}
