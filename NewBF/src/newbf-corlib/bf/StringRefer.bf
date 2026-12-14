// NewBF corlib: what upstream's System.String has for code that looks after
// its own buffers (N47), after BeefLibs/corlib/src/String.bf (MIT, Copyright
// (c) 2019 BeefyTech LLC). Left out of a program that names none of it.
//
// A string whose capacity is under 0 refers to a text that another has: it may
// be read, cut short and moved along, and stops the program where it would grow.
extension String {
	public enum CreateFlags {
		None = 0,
		NullTerminate = 1
	}
	public const String Empty = "";

	public this(StringView strView, CreateFlags flags) : this(strView) {
		if (flags.HasFlag(.NullTerminate)) { this.CStr(); }
	}

	// `bytes` more characters, not set: where they begin.
	public char8* PrepareBuffer(int bytes) {
		if (bytes <= 0) { return null; }
		this.Reserve(this.mLength + bytes + 1);
		char8* ptr = this.mPtr + this.mLength;
		this.mLength += bytes;
		return ptr;
	}

	// The text goes to `str`, without a copy where it is this string's own;
	// this one is empty then, or with `keepRef` refers to it.
	public void MoveTo(String str, bool keepRef = false) {
		if (this.mCapacity <= 0) {
			str.Set(this);
			if (!keepRef) { this.Clear(); }
			return;
		}
		if (str.mCapacity > 0) { Internal.Free(str.mPtr); }
		str.mPtr = this.mPtr;
		str.mLength = this.mLength;
		str.mCapacity = this.mCapacity;
		if (keepRef) { this.mCapacity = -1; return; }
		this.mCapacity = 4;
		this.mPtr = Internal.Malloc(4);
		this.mLength = 0;
	}

	public void Reference(char8* ptr, int length) {
		if (this.mCapacity > 0) { Internal.Free(this.mPtr); }
		this.mPtr = ptr;
		this.mLength = length;
		this.mCapacity = -1;
	}
	public void Reference(char8* ptr, int length, int allocSize) { this.Reference(ptr, length); }
	public void Reference(String str) { this.Reference(str.mPtr, str.mLength); }
	public void Reference(StringView stringView) { this.Reference(stringView.Ptr, stringView.Length); }
	public void Reference(char8* ptr) { this.Reference(ptr, Internal.CStrLen(ptr)); }

	// Leaves out the first `adjBytes` of a text that is referred to.
	public void AdjustPtr(int adjBytes) {
		Runtime.Assert(this.mCapacity <= 0 && (uint)this.mLength >= (uint)adjBytes, "String.AdjustPtr: of a string that refers to another's text, and within it");
		this.mPtr += adjBytes;
		this.mLength -= adjBytes;
	}

	// N47: a list of the parts, each a String, all of the caller's scope.
	public static mixin StackSplit(var target, var splitChar) {
		List<String> strings = scope:mixin List<String>();
		for (StringView strView in target.Split(splitChar)) { String part = scope:mixin String(strView); strings.Add(part); }
		strings
	}
	public static mixin NewOrSet(var target, var source) {
		if (target == null) { target = new String(source); } else { target.Set(source); }
	}
}
