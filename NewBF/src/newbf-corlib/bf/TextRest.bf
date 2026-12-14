// NewBF corlib: what is seldom asked of String and StringView (N47), after
// upstream's String.bf (MIT, Copyright (c) 2019 BeefyTech LLC). Left out of a
// program that names none of it.
extension String {
	public int LastIndexOf(char8 c, int startCheck) { return StringView(this).LastIndexOf(c, startCheck); }
	public bool HasMultibyteChars { get { return StringView(this).HasMultibyteChars; } }

	public static int Compare(char8* strA, int lengthA, char8* strB, int lengthB, bool ignoreCase) {
		return String.Compare(StringView(strA, lengthA), StringView(strB, lengthB), ignoreCase);
	}
	// Of each text at most `length` from where it is said to begin.
	public static int Compare(String strA, int indexA, String strB, int indexB, int length, bool ignoreCase) {
		int lengthA = Math.Min(length, strA.Length - indexA);
		int lengthB = Math.Min(length, strB.Length - indexB);
		return String.Compare(StringView(strA.Ptr + indexA, lengthA), StringView(strB.Ptr + indexB, lengthB), ignoreCase);
	}
}

extension StringView {
	// From `startCheck` down.
	public int LastIndexOf(char8 c, int startCheck) {
		for (int i = startCheck; i >= 0; i--) {
			if (this.mPtr[i] == c) { return i; }
		}
		return -1;
	}
	public bool HasMultibyteChars {
		get {
			for (int i = 0; i < this.mLength; i++) {
				if ((uint8)this.mPtr[i] >= 0x80) { return true; }
			}
			return false;
		}
	}
}
