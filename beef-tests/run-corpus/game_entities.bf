// expect: 42
// N41: entities made of components, found by type, with handles that outlive them, a pool and a fixed step.
using System;
using System.Collections;

struct Vec2 : this(float x, float y)
{
	public float Length => Math.Sqrt(x * x + y * y);
	public static Vec2 operator+(Vec2 a, Vec2 b) => .(a.x + b.x, a.y + b.y);
	public static Vec2 operator*(Vec2 a, float f) => .(a.x * f, a.y * f);
	[Commutable] public static bool operator==(Vec2 a, float f) => a.x == f && a.y == f;
}

abstract class Component
{
	public Entity mOf;
	public virtual void Step(float dt) { }
	public virtual void Ended() { }
}

class Body : Component
{
	public Vec2 mAt, mSpeed;
	public override void Step(float dt) { mAt += mSpeed * dt; }
}

class Life : Component
{
	public float mLeft = 1;
	public override void Step(float dt) { if ((mLeft -= dt) <= 0) mOf.Kill(); }
	public override void Ended() { mOf.mWorld.mLog.AppendF("x{}", mOf.mId); }
}

class Trail : Component
{
	append List<Vec2> mPoints;
	public int Count => mPoints.Count;
	public override void Step(float dt)
	{
		if (let b = mOf.Get<Body>()) mPoints.Add(b.mAt);
	}
}

struct Handle
{
	public int32 mIndex;
	public int32 mAge;
	public static Handle None = .() { mIndex = -1 };
}

class Entity
{
	public World mWorld;
	public int32 mId;
	public bool mDead;
	public List<Component> mParts = new .() ~ DeleteContainerAndItems!(_);
	public T Add<T>() where T : Component, new, class
	{
		T t = new T();
		t.mOf = this;
		mParts.Add(t);
		return t;
	}
	public T Get<T>() where T : Component
	{
		for (let p in mParts) if (let t = p as T) return t;
		return null;
	}
	public void Kill() { mDead = true; }
}

class World
{
	struct Slot { public Entity mEntity; public int32 mAge; }
	List<Slot> mSlots = new .() ~ { for (let s in _) delete s.mEntity; delete _; };
	List<int32> mFree = new .() ~ delete _;
	public String mLog = new .() ~ delete _;
	float mOver;

	public (Entity e, Handle h) Make()
	{
		int32 at;
		if (!mFree.IsEmpty) at = mFree.PopBack();
		else { at = (.)mSlots.Count; mSlots.Add(default); }
		ref Slot s = ref mSlots[at];
		s.mEntity = new .() { mWorld = this, mId = at };
		return (s.mEntity, .() { mIndex = at, mAge = s.mAge });
	}

	public Entity this[Handle h]
	{
		get
		{
			if (h.mIndex < 0 || h.mIndex >= mSlots.Count || mSlots[h.mIndex].mAge != h.mAge) return null;
			return mSlots[h.mIndex].mEntity;
		}
	}

	public int Advance(float time)
	{
		const float cStep = 0.125f;
		mOver += time;
		int steps = 0;
		for (; mOver >= cStep; mOver -= cStep, steps++)
		{
			for (int i < mSlots.Count)
				if (let e = mSlots[i].mEntity)
					for (let p in e.mParts) p.Step(cStep);
			for (var s in ref mSlots)
			{
				if (!(s.mEntity?.mDead ?? false)) continue;
				for (let p in s.mEntity.mParts) p.Ended();
				DeleteAndNullify!(s.mEntity);
				s.mAge++;
				mFree.Add((.)@s.Index);
			}
		}
		return steps;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		World w = scope .();
		let (a, ha) = w.Make();
		a.Add<Body>()..mSpeed = .(1, 2);
		Trail trail = a.Add<Trail>();
		let (b, hb) = w.Make();
		b.Add<Life>().mLeft = 0.5f;
		if (a.Get<Life>() != null || a.Get<Body>() == null || w[hb] != b) bad++;
		if (w.Advance(0.3f) != 2 || w[hb] == null) bad++;
		if (w.Advance(0.5f) != 4 || w[hb] != null || w.mLog != "x1") { Console.WriteLine(w.mLog); bad++; }
		let (c, hc) = w.Make();
		if (hc.mIndex != hb.mIndex || w[hb] != null || w[hc] != c || w[Handle.None] != null) bad++;
		Vec2 at = a.Get<Body>().mAt;
		if (at.x != 0.75f || at.y != 1.5f || trail.Count != 6 || Math.Abs(at.Length - 1.677f) > 0.001f) bad++;
		if (!(Vec2(2, 2) == 2) || 3 == Vec2(3, 4)) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
