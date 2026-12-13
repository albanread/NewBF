// NewBF corlib: `text.ToScopeCStr!()`, the text with a NUL after it, for C,
// which goes when the caller's scope ends.
// Ported from Beef's corlib, Copyright (c) 2019 BeefyTech LLC (MIT).
extension StringView {
	public mixin ToScopeCStr(int maxInlineChars = 128)
	{
		char8* ptr = null;
		if (this.mPtr != null)
		{
			if (this.mLength < maxInlineChars)
			{
				ptr = scope:mixin char8[this.mLength + 1]*;
			}
			else
			{
				ptr = new char8[this.mLength + 1]*;
				defer:mixin delete ptr;
			}
			Internal.MemCpy(ptr, this.mPtr, this.mLength);
			ptr[this.mLength] = (char8)0;
		}
		ptr
	}
}
