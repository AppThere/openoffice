// Prints what AOO 4.1.17's own libbasegfx produces for the clipper tests' inputs.
#include <basegfx/tools/b2dclipstate.hxx>
#include <basegfx/range/b2dpolyrange.hxx>
#include <basegfx/polygon/b2dpolygon.hxx>
#include <basegfx/polygon/b2dpolypolygon.hxx>
#include <basegfx/polygon/b2dpolypolygoncutter.hxx>
#include <rtl/ustring.hxx>
#include <cstdio>
#include <set>
// Declared here so the UNO-generated headers aren't needed; they match AOO's exported symbols.
namespace basegfx { namespace tools {
    class PointIndex;
    B2DPolygon createPolygonFromRect(const B2DRange&);
    rtl::OUString exportToSvgD(const B2DPolyPolygon&, bool, bool, bool);
    bool importFromSvgD(B2DPolyPolygon&, const rtl::OUString&, bool, std::set<PointIndex>*);
}}
using namespace basegfx;

static void out(const char* name, const B2DPolyPolygon& p) {
    rtl::OString s = rtl::OUStringToOString(tools::exportToSvgD(p, true, true, false), RTL_TEXTENCODING_UTF8);
    printf("%s\t%s\n", name, s.getStr());
}
static B2DPolyPolygon imp(const char* s) {
    B2DPolyPolygon p; tools::importFromSvgD(p, rtl::OUString::createFromAscii(s), false, 0); return p;
}

int main() {
    // genericclipper
    B2DPolygon si;
    si.append(B2DPoint(0,0)); si.append(B2DPoint(0,100)); si.append(B2DPoint(75,100));
    si.append(B2DPoint(75,50)); si.append(B2DPoint(25,50)); si.append(B2DPoint(25,150));
    si.append(B2DPoint(100,150)); si.append(B2DPoint(100,0)); si.setClosed(true);
    B2DPolygon sr = tools::createPolygonFromRect(B2DRange(0,90,20,150));
    const B2DPolyPolygon a(tools::prepareForPolygonOperation(si));
    const B2DPolyPolygon b(tools::prepareForPolygonOperation(sr));
    out("generic.lhs", a); out("generic.rhs", b);
    out("generic.or", tools::solvePolygonOperationOr(a, b));
    out("generic.xor", tools::solvePolygonOperationXor(a, b));
    out("generic.and", tools::solvePolygonOperationAnd(a, b));
    out("generic.diff", tools::solvePolygonOperationDiff(a, b));

    // boxclipper
    B2DRange aCenter(100, 100, -100, -100), aOffside(800, 800, 1000, 1000);
    B2DRange aNorth(100, 0, -100, -200), aSouth(100, 200, -100, 0);
    B2DRange aEast(0, 100, 200, -100), aWest(-200, 100, 0, -100);
    B2DRange aNE(0, 0, 200, -200), aSE(0, 0, 200, 200), aSW(0, 0, -200, 200), aNW(0, 0, -200, -200);
    B2DRange aN2(-150, 50, 150, 350), aS2(-150, -50, 150, -350), aE2(50, -150, 350, 150), aW2(-50, -150, -350, 150);
    const B2VectorOrientation N = ORIENTATION_NEGATIVE;
    struct Case { const char* name; B2DPolyRange r; };
    Case cs[15];
    cs[0].name="disjunct"; cs[0].r.appendElement(aCenter,N); cs[0].r.appendElement(aOffside,N);
    cs[1].name="equal"; cs[1].r.appendElement(aCenter,N); cs[1].r.appendElement(aCenter,N);
    B2DRange others[8] = {aNorth, aEast, aSouth, aWest, aNE, aSE, aSW, aNW};
    const char* on[8] = {"intersectionN","intersectionE","intersectionS","intersectionW","intersectionNE","intersectionSE","intersectionSW","intersectionNW"};
    for (int i=0;i<8;++i) { cs[2+i].name=on[i]; cs[2+i].r.appendElement(aCenter,N); cs[2+i].r.appendElement(others[i],N); }
    cs[10].name="ringIntersection"; cs[10].r.appendElement(aN2,N); cs[10].r.appendElement(aE2,N); cs[10].r.appendElement(aS2,N);
    cs[11].name="ringIntersection2"; cs[11].r = cs[10].r; cs[11].r.appendElement(aW2,N);
    cs[12].name="ringIntersectExtraStrip"; cs[12].r = cs[11].r; cs[12].r.appendElement(B2DRange(0,-25,200,25),N);
    cs[13].name="complexIntersections";
    { B2DRange l[11]={aCenter,aOffside,aCenter,aNorth,aEast,aSouth,aWest,aNE,aSE,aSW,aNW}; for(int i=0;i<11;++i) cs[13].r.appendElement(l[i],N); }
    cs[14].name="randomIntersections";
    {
        extern const char* randomSvg;
        B2DPolyPolygon rp = imp(randomSvg);
        for (sal_uInt32 i=0;i<rp.count();++i) cs[14].r.appendElement(rp.getB2DPolygon(i).getB2DRange(), N, 1);
    }
    for (int i=0;i<15;++i) {
        char n[128];
        snprintf(n, sizeof n, "box.%s", cs[i].name); out(n, cs[i].r.solveCrossovers());
        B2DPolyPolygon g;
        for (sal_uInt32 j=0;j<cs[i].r.count();++j) {
            B2DPolygon rect = tools::createPolygonFromRect(cs[i].r.getElement(j).head);
            if (cs[i].r.getElement(j).tail.head == ORIENTATION_NEGATIVE) rect.flip();
            g.append(rect);
        }
        snprintf(n, sizeof n, "generic.%s", cs[i].name); out(n, tools::solveCrossovers(g));
    }

    // clipstate
    B2DRange cC(100,100,-100,-100), cN(-10,-110,10,-90), cW(-110,-10,-90,10), cS(-10,110,10,90), cE(110,-10,90,10);
    tools::B2DClipState u1, u2, in, x, su;
    u1.unionRange(cC); u1.unionRange(cN); u1.unionRange(cW); u1.unionRange(cS); u1.unionRange(cE);
    u2.makeNull(); u2.unionRange(cC); u2.unionRange(cN); u2.unionRange(cW); u2.unionRange(cS); u2.unionRange(cE);
    in.intersectRange(cC); in.intersectRange(cN); in.intersectRange(cW); in.intersectRange(cS); in.intersectRange(cE);
    x.makeNull(); x.xorRange(cC); x.xorRange(cN); x.xorRange(cW); x.xorRange(cS); x.xorRange(cE);
    su.intersectRange(cC); su.subtractRange(cN); su.subtractRange(cW); su.subtractRange(cS); su.subtractRange(cE);
    printf("clip.union1.cleared\t%d\n", u1.isCleared() ? 1 : 0);
    out("clip.union", u2.getClipPoly()); out("clip.intersect", in.getClipPoly());
    out("clip.xor", x.getClipPoly()); out("clip.subtract", su.getClipPoly());
    tools::B2DClipState m;
    m.intersectPolyPolygon(imp("m100 10v90h-90v10h-20v-10h-90v-90h-10v-20h10v-90h90v-10h20v10h90v90h10v20z"));
    m.subtractRange(B2DRange(-20,-150,20,0)); m.subtractRange(B2DRange(-150,-20,0,20));
    m.xorRange(B2DRange(-150,-150,150,150));
    out("clip.mixed", m.getClipPoly());
    return 0;
}
