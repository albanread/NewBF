// N49: the workspace chose `Quick` for this one, and its list is empty.
public class Bare
{
	public static int32 Seen()
	{
#if DEBUG || RELEASE || NOT_CHOSEN || LIB_OWN || BF_DEPENDS_LIB
		return 0;
#elif EVERYWHERE
		return 1;
#else
		return 0;
#endif
	}
}
