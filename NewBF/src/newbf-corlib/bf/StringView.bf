// NewBF corlib — System.StringView (N27): a non-owning view of chars, the
// pointer and length of upstream's StringView (BeefLibs corlib String.bf,
// MIT, Copyright (c) 2019 BeefyTech LLC). A String converts to it
// implicitly; a string literal is a String, so it converts too.
struct StringView {
	public char8* mPtr;
	public int mLength;

	public this() {
		this.mPtr = null;
		this.mLength = 0;
	}
	public this(String s) {
		this.mPtr = s.Ptr();
		this.mLength = s.Length();
	}
	public this(String s, int offset) {
		this.mPtr = s.Ptr() + offset;
		this.mLength = s.Length() - offset;
	}
	public this(String s, int offset, int length) {
		this.mPtr = s.Ptr() + offset;
		this.mLength = length;
	}
	public this(char8* ptr, int length) {
		this.mPtr = ptr;
		this.mLength = length;
	}

	public int Length { get { return this.mLength; } }
	public char8* Ptr { get { return this.mPtr; } }
	public bool IsEmpty { get { return this.mLength == 0; } }
	public char8 this[int i] { get { return this.mPtr[i]; } }

	// The length of a NUL-terminated literal; a string literal (or `null`)
	// used where a StringView is expected is viewed through it.
	public static int CStrLen(char8* p) {
		if (p == null) { return 0; }
		int n = 0;
		while (p[n] != 0) { n = n + 1; }
		return n;
	}

	public static implicit operator StringView(String s) {
		return StringView(s);
	}

	public bool Equals(StringView other) {
		if (this.mLength != other.mLength) { return false; }
		for (int i = 0; i < this.mLength; i++) {
			if (this.mPtr[i] != other.mPtr[i]) { return false; }
		}
		return true;
	}
	public static bool operator==(StringView a, StringView b) {
		return a.Equals(b);
	}
	public static bool operator!=(StringView a, StringView b) {
		return !a.Equals(b);
	}
	public void ToString(String outStr) {
		for (int i = 0; i < this.mLength; i++) {
			outStr.Append(this.mPtr[i]);
		}
	}
}
