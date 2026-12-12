// expect: 0
// N30: anonymous subclasses and `append`. `scope Owner() { override … }`
// makes an object of an unnamed subclass of Owner whose members override
// Owner's. An `append` field is an object the owner makes (`.(args)` passes
// its constructor arguments) and frees after the field's own destructor;
// `append T[n]*` in a constructor is zeroed memory that lives as long as the
// object.
using System;
using System.Collections;

class Program {
	static int sItemDtors;
	static int sOwnerDtors;

	class Item {
		public ~this() { sItemDtors++; }
	}

	class Owner {
		public append List<Item> mItems ~ ClearAndDeleteItems!(_);
		public append String mName = .(16);
		public int mTail = 5;
		public virtual int Kind() { return 1; }
		public ~this() { sOwnerDtors++; }
	}

	class Blocky {
		public uint8* mBytes;
		public int32* mInts;
		[AllowAppend]
		public this(int16 n) {
			uint8* p = append uint8[n]*;
			for (int k < n) { p[k] = (uint8)(0xA0 | k); }
			mBytes = p;
			int32* q = append int32[2]*;
			q[1] = 77;
			mInts = q;
		}
	}

	static int KindOf(Owner o) { return o.Kind(); }

	public static int32 Main() {
		int32 bad = 0;
		{
			let owner = scope Owner();
			for (int i < 4) { owner.mItems.Add(new .()); }
			owner.mName.Append("abc");
			if (owner.mName != "abc" || owner.mTail != 5 || owner.Kind() != 1) { bad |= 1; }
		}
		if (sItemDtors != 4 || sOwnerDtors != 1) { bad |= 2; }

		{
			let owner = scope Owner()
				{
					public override int Kind() { return 2; }
				};
			owner.mItems.Add(new .());
			if (owner.Kind() != 2 || KindOf(owner) != 2 || owner.mTail != 5) { bad |= 4; }
		}
		if (sItemDtors != 5 || sOwnerDtors != 2) { bad |= 8; }

		Blocky b = new Blocky(3);
		if (b.mBytes[0] != 0xA0 || b.mBytes[2] != 0xA2) { bad |= 16; }
		if (b.mInts[0] != 0 || b.mInts[1] != 77) { bad |= 32; }
		delete b;
		return bad;
	}
}
