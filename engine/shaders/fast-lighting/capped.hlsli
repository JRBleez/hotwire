// Fast Lighting (HOTWIRE_FAST_LIGHTING): included before a program of shaders/replace, it makes each of the
// program's rays end after FAST_RAYS_CAP metres (or at its own start, if that is further). What a ray would have
// hit past that is a miss. The programs are not changed. From PengVIn by joshdude (GPL-3.0),
// `tmax_cap_for`: https://git.gtahub.st/joshdude/PengVIn
RayDesc hotwire_capped(RayDesc ray)
{
    ray.TMax = min(ray.TMax, max(FAST_RAYS_CAP, ray.TMin));
    return ray;
}

// A macro does not expand itself, so the call below is the query's own.
#define TraceRayInline(structure, flags, mask, ray) TraceRayInline(structure, flags, mask, hotwire_capped(ray))
