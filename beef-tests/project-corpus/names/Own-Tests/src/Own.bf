// N49: a project with settings and no list among them is as one without.
public class Own
{
	public static int32 Seen()
	{
#if DEBUG && BF_DEPENDS_LIB && !BF_DEPENDS_BARE
		return 1;
#else
		return 0;
#endif
	}
}
