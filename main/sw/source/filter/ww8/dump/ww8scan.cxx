/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"



#include <algorithm>
#include <functional>

#include <string.h>			// memset()
#include <osl/endian.h>
#include <rtl/tencinfo.h>

#ifdef DUMP

#define ERR_SWG_READ_ERROR 1234
#define ASSERT( a, b )

#else						// dump
#include <swerror.h>	  	// ERR_WW6_...
#include <errhdl.hxx>		// ASSERT()
#include <swtypes.hxx>		// DELETEZ

#endif		                // dump
#include <tools/debug.hxx>
#include "ww8scan.hxx"

#define ASSERT_RET_ON_FAIL( aCon, aError, aRet ) \
    ASSERT(aCon, aError); \
    if (!(aCon)) \
        return aRet;

//-begin
namespace SL
{
#   define IMPLCONSTSTRINGARRAY(X) const char a##X[] = "" #X ""
    IMPLCONSTSTRINGARRAY(ObjectPool);
    IMPLCONSTSTRINGARRAY(1Table);
    IMPLCONSTSTRINGARRAY(0Table);
    IMPLCONSTSTRINGARRAY(Data);
    IMPLCONSTSTRINGARRAY(CheckBox);
    IMPLCONSTSTRINGARRAY(TextBox);
    IMPLCONSTSTRINGARRAY(TextField);
    IMPLCONSTSTRINGARRAY(MSMacroCmds);
}

template<class C> bool wwString<C>::TestBeltAndBraces(const SvStream& rStrm)
{
    bool bRet = false;
    sal_uInt32 nOldPos = rStrm.Tell();
    SvStream &rMutableStrm = const_cast<SvStream &>(rStrm);
    sal_uInt32 nLen = rMutableStrm.Seek(STREAM_SEEK_TO_END);
    rMutableStrm.Seek(nOldPos);
	C nBelt;
    rMutableStrm >> nBelt;
    nBelt *= sizeof(C);
    if (nOldPos + sizeof(C) + nBelt + sizeof(C) <= nLen &&
        !rStrm.GetError() && !rStrm.IsEof())
    {
        rMutableStrm.SeekRel(nBelt);
        if (!rStrm.GetError())
        {
            C cBraces;
            rMutableStrm >> cBraces;
            if (!rMutableStrm.GetError() && cBraces == 0)
                bRet = true;
        }
    }
    rMutableStrm.Seek(nOldPos);
	return bRet;
}



wwSprmParser::wwSprmParser(int nVersion) : mnVersion(nVersion)
{
    ASSERT((mnVersion >= 6 && mnVersion <= 8), "Impossible value for version");

    mnDelta = (8 > mnVersion) ? 0 : 1;

    if (mnVersion < 8)
        mpKnownSprms = GetWW6SprmSearcher();
    else
        mpKnownSprms = GetWW8SprmSearcher();
}


//-end


inline sal_uInt16 Get_UShort( sal_uInt8 *& p )
{
    sal_uInt16 n = SVBT16ToShort( *(SVBT16*)p );
    p += 2;
    return n;
}


inline sal_uLong Get_ULong( sal_uInt8 *& p )
{
    sal_uLong n = SVBT32ToUInt32( *(SVBT32*)p );
    p += 4;
    return n;
}


WW8SprmIter::WW8SprmIter(const sal_uInt8* pSprms_, long nLen_,
    const wwSprmParser &rParser)
    :  mrSprmParser(rParser), pSprms( pSprms_), nRemLen( nLen_)
{
	UpdateMyMembers();
}

void WW8SprmIter::SetSprms(const sal_uInt8* pSprms_, long nLen_)
{
	pSprms = pSprms_;
	nRemLen = nLen_;
	UpdateMyMembers();
}

const sal_uInt8* WW8SprmIter::operator ++( int )
{
	if (nRemLen > 0)
	{
		pSprms += nAktSize;
		nRemLen -= nAktSize;
		UpdateMyMembers();
	}
	return pSprms;
}

void WW8SprmIter::UpdateMyMembers()
{
	if (pSprms && nRemLen > 0)
	{
        nAktId = mrSprmParser.GetSprmId(pSprms);
		nAktId = 0;
		pAktParams = 0;
		nAktSize = 0;
		nRemLen = 0;
	}
}

const sal_uInt8* WW8SprmIter::FindSprm(sal_uInt16 nId)
{
    while(GetSprms())
    {
        if( GetAktId() == nId )
            return GetAktParams();              // SPRM found!
        operator ++(0);
    }

    return 0;                                   // SPRM _not_ found
}

//-----------------------------------------
//		temporaerer Test
//-----------------------------------------
// WW8PLCFx_PCDAttrs halten sich an WW8PLCF_Pcd fest und besitzen deshalb keine
// eigenen Iteratoren. Alle sich auf Iteratoren beziehenden Methoden
// sind deshalb Dummies.

WW8PLCFx_PCDAttrs::WW8PLCFx_PCDAttrs(sal_uInt8 nVersion, WW8PLCFx_PCD* pPLCFx_PCD,
    const WW8ScannerBase* pBase)
    : WW8PLCFx(nVersion, true), pPcdI(pPLCFx_PCD->GetPLCFIter()),
    pPcd(pPLCFx_PCD), pGrpprls(pBase->pPieceGrpprls),
    nGrpprls(pBase->nPieceGrpprls)
{
}

sal_uLong WW8PLCFx_PCDAttrs::GetIdx() const
{
	return 0;
}

void WW8PLCFx_PCDAttrs::SetIdx( sal_uLong )
{
}

bool WW8PLCFx_PCDAttrs::SeekPos(WW8_CP )
{
	return true;
}


WW8_CP WW8PLCFx_PCDAttrs::Where()
{
	return ( pPcd ) ? pPcd->Where() : LONG_MAX;
}

void WW8PLCFx_PCDAttrs::GetSprms(WW8PLCFxDesc* p)
{
	void* pData;

	p->bRealLineEnd = false;
	if ( !pPcdI || !pPcdI->Get(p->nStartPos, p->nEndPos, pData) )
	{
		// PLCF fully processed
		p->nStartPos = p->nEndPos = LONG_MAX;
		p->pMemPos = 0;
        p->nSprmsLen = 0;
		return;
	}

	sal_uInt16 nPrm = SVBT16ToShort( ( (WW8_PCD*)pData )->prm );
	if ( nPrm & 1 )
	{
        // PRM Variant 2
		sal_uInt16 nSprmIdx = nPrm >> 1;

		if( nSprmIdx >= nGrpprls )
        {
			// Invalid Index
			p->nStartPos = p->nEndPos = LONG_MAX;
			p->pMemPos = 0;
            p->nSprmsLen = 0;
			return;
		}
		const sal_uInt8* pSprms = pGrpprls[ nSprmIdx ];

		p->nSprmsLen = SVBT16ToShort( pSprms );	// Length
		pSprms += 2;
		p->pMemPos = pSprms;					// Position
	}
	else
	{
        // PRM Variante 1:  Sprm wird direkt in Member-Var abgelegt
		/*
			Dies sind die Attr, die in der Piece-Table stehen, statt im Text !
		*/

		if(8 > GetVersion())
		{
			aShortSprm[0] = (sal_uInt8)( ( nPrm & 0xfe) >> 1 );
			aShortSprm[1] = (sal_uInt8)(   nPrm         >> 8 );
			p->nSprmsLen = ( nPrm ) ? 2 : 0;		// Laenge

			// store Postion of internal mini storage in Data Pointer
			p->pMemPos = aShortSprm;
		}
		else
		{
			p->pMemPos = 0;
            p->nSprmsLen = 0;
			sal_uInt8 nSprmListIdx = (sal_uInt8)((nPrm & 0xfe) >> 1);
			if( nSprmListIdx )
			{
				// process Sprm Id Matching as explained in MS Doku
				//
				// ''Property Modifier(variant 1) (PRM)''
				// see file: s62f39.htm
				//
				// Since isprm is 7 bits, rgsprmPrm can hold 0x80 entries.
				static const sal_uInt16 aSprmId[0x80] =
                {
				    // sprmNoop, sprmNoop, sprmNoop, sprmNoop
				    0x0000,0x0000,0x0000,0x0000,
					// sprmPIncLvl, sprmPJc, sprmPFSideBySide, sprmPFKeep
					0x2402,0x2403,0x2404,0x2405,
                    // sprmPFKeepFollow, sprmPFPageBreakBefore, sprmPBrcl,
                    // sprmPBrcp
					0x2406,0x2407,0x2408,0x2409,
					// sprmPIlvl, sprmNoop, sprmPFNoLineNumb, sprmNoop
					0x260A,0x0000,0x240C,0x0000,
					// sprmNoop, sprmNoop, sprmNoop, sprmNoop
					0x0000,0x0000,0x0000,0x0000,
                    // sprmNoop, sprmNoop, sprmNoop, sprmNoop
				    0x0000,0x0000,0x0000,0x0000,
					// sprmPFInTable, sprmPFTtp, sprmNoop, sprmNoop
					0x2416,0x2417,0x0000,0x0000,
					// sprmNoop, sprmPPc,  sprmNoop, sprmNoop
					0x0000,0x261B,0x0000,0x0000,
                    // sprmNoop, sprmNoop, sprmNoop, sprmNoop
					0x0000,0x0000,0x0000,0x0000,
                    // sprmNoop, sprmPWr,  sprmNoop, sprmNoop
					0x0000,0x2423,0x0000,0x0000,
                    // sprmNoop, sprmNoop, sprmNoop, sprmNoop
					0x0000,0x0000,0x0000,0x0000,
					// sprmPFNoAutoHyph, sprmNoop, sprmNoop, sprmNoop
					0x242A,0x0000,0x0000,0x0000,
                    // sprmNoop, sprmNoop, sprmPFLocked, sprmPFWidowControl
					0x0000,0x0000,0x2430,0x2431,
                    // sprmNoop, sprmPFKinsoku, sprmPFWordWrap,
                    // sprmPFOverflowPunct
					0x0000,0x2433,0x2434,0x2435,
                    // sprmPFTopLinePunct, sprmPFAutoSpaceDE,
                    // sprmPFAutoSpaceDN, sprmNoop
					0x2436,0x2437,0x2438,0x0000,
					// sprmNoop, sprmPISnapBaseLine, sprmNoop, sprmNoop
					0x0000,0x243B,0x000,0x0000,
					// sprmNoop, sprmCFStrikeRM, sprmCFRMark, sprmCFFldVanish
					0x0000,0x0800,0x0801,0x0802,
					// sprmNoop, sprmNoop, sprmNoop, sprmCFData
					0x0000,0x0000,0x0000,0x0806,
					// sprmNoop, sprmNoop, sprmNoop, sprmCFOle2
					0x0000,0x0000,0x0000,0x080A,
					// sprmNoop, sprmCHighlight, sprmCFEmboss, sprmCSfxText
					0x0000,0x2A0C,0x0858,0x2859,
					// sprmNoop, sprmNoop, sprmNoop, sprmCPlain
					0x0000,0x0000,0x0000,0x2A33,
					// sprmNoop, sprmCFBold, sprmCFItalic, sprmCFStrike
					0x0000,0x0835,0x0836,0x0837,
					// sprmCFOutline, sprmCFShadow, sprmCFSmallCaps, sprmCFCaps,
					0x0838,0x0839,0x083a,0x083b,
					// sprmCFVanish, sprmNoop, sprmCKul, sprmNoop,
					0x083C,0x0000,0x2A3E,0x0000,
					// sprmNoop, sprmNoop, sprmCIco, sprmNoop,
					0x0000,0x0000,0x2A42,0x0000,
					// sprmCHpsInc, sprmNoop, sprmCHpsPosAdj, sprmNoop,
					0x2A44,0x0000,0x2A46,0x0000,
					// sprmCIss, sprmNoop, sprmNoop, sprmNoop,
					0x2A48,0x0000,0x0000,0x0000,
					// sprmNoop, sprmNoop, sprmNoop, sprmNoop,
					0x0000,0x0000,0x0000,0x0000,
					// sprmNoop, sprmNoop, sprmNoop, sprmCFDStrike,
					0x0000,0x0000,0x0000,0x2A53,
					// sprmCFImprint, sprmCFSpec, sprmCFObj, sprmPicBrcl,
					0x0854,0x0855,0x0856,0x2E00,
					// sprmPOutLvl, sprmPFBiDi, sprmNoop, sprmNoop,
					0x2640,0x2441,0x0000,0x0000,
					// sprmNoop, sprmNoop, sprmPPnbrRMarkNot
					0x0000,0x0000,0x0000,0x0000
				};

				// find real Sprm Id:
				sal_uInt16 nSprmId = aSprmId[ nSprmListIdx ];

				if( nSprmId )
				{
					// move Sprm Id and Sprm Param to internal mini storage:
					aShortSprm[0] = (sal_uInt8)( ( nSprmId & 0x00ff)      );
					aShortSprm[1] = (sal_uInt8)( ( nSprmId & 0xff00) >> 8 );
					aShortSprm[2] = (sal_uInt8)( nPrm >> 8 );

					// store Sprm Length in member:
					p->nSprmsLen = ( nPrm ) ? 3 : 0;

					// store Postion of internal mini storage in Data Pointer
					p->pMemPos = aShortSprm;
				}
			}
		}
	}
}

//------------------------------------------------------------------------

WW8PLCFx_PCD::WW8PLCFx_PCD(sal_uInt8 nVersion, WW8PLCFpcd* pPLCFpcd,
    WW8_CP nStartCp, bool bVer67P)
    : WW8PLCFx(nVersion, false), nClipStart(-1)
{
	// eigenen Iterator konstruieren
	pPcdI = new WW8PLCFpcd_Iter(*pPLCFpcd, nStartCp);
	bVer67= bVer67P;
}

WW8PLCFx_PCD::~WW8PLCFx_PCD()
{
    // pPcd-Dtor which in called from WW8ScannerBase
	delete pPcdI;
}

sal_uLong WW8PLCFx_PCD::GetIMax() const
{
	return pPcdI ? pPcdI->GetIMax() : 0;
}

sal_uLong WW8PLCFx_PCD::GetIdx() const
{
	return pPcdI ? pPcdI->GetIdx() : 0;
}

void WW8PLCFx_PCD::SetIdx( sal_uLong nIdx )
{
	if (pPcdI)
		pPcdI->SetIdx( nIdx );
}

bool WW8PLCFx_PCD::SeekPos(WW8_CP nCpPos)
{
	return pPcdI ? pPcdI->SeekPos( nCpPos ) : false;
}

WW8_CP WW8PLCFx_PCD::Where()
{
	return pPcdI ? pPcdI->Where() : LONG_MAX;
}

long WW8PLCFx_PCD::GetNoSprms( long& rStart, long& rEnd, long& rLen )
{
	void* pData;
	rLen = 0;

	if ( !pPcdI || !pPcdI->Get(rStart, rEnd, pData) )
	{
		rStart = rEnd = LONG_MAX;
		return -1;
	}
	return pPcdI->GetIdx();
}

WW8PLCFx& WW8PLCFx_PCD::operator ++( int )
{
	if (pPcdI)
		(*pPcdI)++;
	else
		ASSERT( !this, "pPcdI fehlt");
	return *this;
}

WW8_FC WW8PLCFx_PCD::AktPieceStartCp2Fc( WW8_CP nCp )
{
	WW8_CP nCpStart, nCpEnd;
	void* pData;

	if ( !pPcdI->Get(nCpStart, nCpEnd, pData) )
    {
		ASSERT( !this, "AktPieceStartCp2Fc() with false Cp found (1)" );
		return LONG_MAX;
	}

	ASSERT( nCp >= nCpStart && nCp < nCpEnd,
        "AktPieceCp2Fc() with false Cp found (2)" );

	if( nCp < nCpStart )
		nCp = nCpStart;
	if( nCp >= nCpEnd )
		nCp = nCpEnd - 1;

	bool bIsUnicode = false;
	WW8_FC nFC = SVBT32ToUInt32( ((WW8_PCD*)pData)->fc );
	if( !bVer67 )
		nFC = WW8PLCFx_PCD::TransformPieceAddress( nFC, bIsUnicode );

	return nFC + (nCp - nCpStart) * (bIsUnicode ? 2 : 1);
}


void WW8PLCFx_PCD::AktPieceFc2Cp( long& rStartPos, long& rEndPos,
	const WW8ScannerBase *pSBase )
{
	//No point going anywhere with this
	if ((rStartPos == LONG_MAX) && (rEndPos == LONG_MAX))
		return;

	rStartPos = pSBase->WW8Fc2Cp( rStartPos );
	rEndPos = pSBase->WW8Fc2Cp( rEndPos );
}

WW8_CP WW8PLCFx_PCD::AktPieceStartFc2Cp( WW8_FC nStartPos )
{
	WW8_CP nCpStart, nCpEnd;
	void* pData;
	if ( !pPcdI->Get( nCpStart, nCpEnd, pData ) )
	{
 		ASSERT( !this, "AktPieceStartFc2Cp() - Fehler" );
		return LONG_MAX;
	}
	bool bIsUnicode = false;
	sal_Int32 nFcStart  = SVBT32ToUInt32( ((WW8_PCD*)pData)->fc );
	if( !bVer67 )
		nFcStart = WW8PLCFx_PCD::TransformPieceAddress( nFcStart, bIsUnicode );

	sal_Int32 nUnicodeFactor = bIsUnicode ? 2 : 1;

	if( nStartPos < nFcStart )
		nStartPos = nFcStart;

	if( nStartPos >= nFcStart + (nCpEnd - nCpStart)     * nUnicodeFactor )
		nStartPos  = nFcStart + (nCpEnd - nCpStart - 1) * nUnicodeFactor;

	return nCpStart + (nStartPos - nFcStart) / nUnicodeFactor;
}


short WW8_BRC::DetermineBorderProperties(bool bVer67, short *pSpace,
    sal_uInt8 *pCol, short *pIdx) const
{
	/*
        Word does not factor the width of the border into the width/height
        stored in the information for graphic/table/object widths, so we need
        to figure out this extra width here and utilize the returned size in
        our calculations
	*/
    short nMSTotalWidth;
    sal_uInt8 nCol;
    short nIdx,nSpace;
	if( bVer67 )
	{
		sal_uInt16 aBrc1 = SVBT16ToShort(aBits1);
		nCol = ((aBrc1 >> 6) & 0x1f);	// aBor.ico
        nSpace = (aBrc1 & 0xF800) >> 11;
        nMSTotalWidth *= nIdx;
        nMSTotalWidth *= 15;
	}
	else
	{
    }

    if (pIdx)
        *pIdx = nIdx;
    if (pSpace)
        *pSpace = nSpace*20;
    if (pCol)
        *pCol = nCol;
	return nMSTotalWidth;
}

WW8_CP WW8ScannerBase::WW8Fc2Cp( WW8_FC nFcPos ) const
{
	WW8_CP nFallBackCpEnd = LONG_MAX;
	if( nFcPos == LONG_MAX )
		return nFallBackCpEnd;

    bool bIsUnicode = false;
	if( pPieceIter )    // Complex File ?
	{
		sal_uLong nOldPos = pPieceIter->GetIdx();

		for (pPieceIter->SetIdx(0);
			pPieceIter->GetIdx() < pPieceIter->GetIMax();(*pPieceIter)++)
		{
			long nCpStart, nCpEnd;
			void* pData;
			if( !pPieceIter->Get( nCpStart, nCpEnd, pData ) )
			{	// ausserhalb PLCFfpcd ?
				ASSERT( !this, "PLCFpcd-WW8Fc2Cp() ging schief" );
				break;
				// found
				WW8_CP nTempCp =
					nCpStart + ((nFcPos - nFcStart) / (bIsUnicode ? 2 : 1));
				if (nFcPos < nFcStart + nLen)
				{
					pPieceIter->SetIdx( nOldPos );
					return nTempCp;
				}
				else if (nFcPos == nFcStart + nLen)
				{
					//Keep this cp as its on a piece boundary because we might
					//need it if tests fail
					nFallBackCpEnd = nTempCp;
				}
			}
		}
		// not found
		pPieceIter->SetIdx( nOldPos );		// not found
		/*
		If it was not found, then this is because it has fallen between two
		stools, i.e. either it is the last cp/fc of the last piece, or it is
		the last cp/fc of a disjoint piece.
		*/
		return nFallBackCpEnd;
	}
	// No complex file
    if (pWw8Fib->fExtChar)
        bIsUnicode=true;
	return ((nFcPos - pWw8Fib->fcMin) / (bIsUnicode ? 2 : 1));
}

WW8_FC WW8ScannerBase::WW8Cp2Fc(WW8_CP nCpPos, bool* pIsUnicode,
    WW8_CP* pNextPieceCp, bool* pTestFlag) const
{
	if( pTestFlag )
		*pTestFlag = true;
	if( LONG_MAX == nCpPos )
		return LONG_MAX;

    bool bIsUnicode;

WW8ScannerBase::WW8ScannerBase( SvStream* pSt, SvStream* pTblSt,
    SvStream* pDataSt, const WW8Fib* pWwFib )
    : pWw8Fib(pWwFib), pMainFdoa(0), pHdFtFdoa(0), pMainTxbx(0),
    pMainTxbxBkd(0), pHdFtTxbx(0), pHdFtTxbxBkd(0), pMagicTables(0),
    pPieceGrpprls(0)
{
	pPiecePLCF = OpenPieceTable( pTblSt, pWw8Fib );				// Complex
	if( pPiecePLCF )
	{
		pPieceIter = new WW8PLCFpcd_Iter( *pPiecePLCF );
		pPLCFx_PCD = new WW8PLCFx_PCD( pWwFib->nVersion, pPiecePLCF, 0,
            8 > pWw8Fib->nVersion );
		pPLCFx_PCDAttrs = new WW8PLCFx_PCDAttrs( pWwFib->nVersion, pPLCFx_PCD,
            this);
	}
	else
	{
		pPieceIter = 0;
		pPLCFx_PCD = 0;
		pPLCFx_PCDAttrs = 0;
	}

	// pChpPLCF and pPapPLCF may NOT be created before pPLCFx_PCD !!
	pChpPLCF = new WW8PLCFx_Cp_FKP( pSt, pTblSt, pDataSt, *this, CHP );	// CHPX
	pPapPLCF = new WW8PLCFx_Cp_FKP( pSt, pTblSt, pDataSt, *this, PAP );	// PAPX

	pSepPLCF = new WW8PLCFx_SEPX(   pSt, pTblSt, *pWwFib, 0 );			// SEPX

	// Footnotes
	pFtnPLCF = new WW8PLCFx_SubDoc( pTblSt, pWwFib->nVersion, 0,
        pWwFib->fcPlcffndRef, pWwFib->lcbPlcffndRef, pWwFib->fcPlcffndTxt,
        pWwFib->lcbPlcffndTxt, 2 );
	// Endnotes
	pEdnPLCF = new WW8PLCFx_SubDoc( pTblSt, pWwFib->nVersion, 0,
        pWwFib->fcPlcfendRef, pWwFib->lcbPlcfendRef, pWwFib->fcPlcfendTxt,
        pWwFib->lcbPlcfendTxt, 2 );
	// Anmerkungen
	pAndPLCF = new WW8PLCFx_SubDoc( pTblSt, pWwFib->nVersion, 0,
        pWwFib->fcPlcfandRef, pWwFib->lcbPlcfandRef, pWwFib->fcPlcfandTxt,
        pWwFib->lcbPlcfandTxt, (8 > pWwFib->nVersion) ? 20 : 30 );

	// Fields Main Text
	pFldPLCF    = new WW8PLCFx_FLD(pTblSt, *pWwFib, MAN_MAINTEXT);
	// Fields Header / Footer
	pFldHdFtPLCF= new WW8PLCFx_FLD(pTblSt, *pWwFib, MAN_HDFT);
	// Fields Footnote
	pFldFtnPLCF = new WW8PLCFx_FLD(pTblSt, *pWwFib, MAN_FTN);
	// Fields Endnote
	pFldEdnPLCF = new WW8PLCFx_FLD(pTblSt, *pWwFib, MAN_EDN);
	// Fields Anmerkungen
	pFldAndPLCF = new WW8PLCFx_FLD(pTblSt, *pWwFib, MAN_AND);
	// Fields in Textboxes in Main Text
	pFldTxbxPLCF= new WW8PLCFx_FLD(pTblSt, *pWwFib, MAN_TXBX);
	// Fields in Textboxes in Header / Footer
	pFldTxbxHdFtPLCF = new WW8PLCFx_FLD(pTblSt,*pWwFib,MAN_TXBX_HDFT);

	// Note: 6 stands for "6 OR 7",  7 stands for "ONLY 7"
	switch( pWw8Fib->nVersion )
	{
        case 6:
        case 7:
            if( pWwFib->fcPlcfdoaMom && pWwFib->lcbPlcfdoaMom )
            {
                pMainFdoa = new WW8PLCFspecial( pTblSt, pWwFib->fcPlcfdoaMom,
                    pWwFib->lcbPlcfdoaMom, 6 );
            }
            if( pWwFib->fcPlcfdoaHdr && pWwFib->lcbPlcfdoaHdr )
            {
                pHdFtFdoa = new WW8PLCFspecial( pTblSt, pWwFib->fcPlcfdoaHdr,
                pWwFib->lcbPlcfdoaHdr, 6 );
            }
            break;
        case 8:
            if( pWwFib->fcPlcfspaMom && pWwFib->lcbPlcfspaMom )
            {
                pMainFdoa = new WW8PLCFspecial( pTblSt, pWwFib->fcPlcfspaMom,
                    pWwFib->lcbPlcfspaMom, 26 );
            }
            if( pWwFib->fcPlcfspaHdr && pWwFib->lcbPlcfspaHdr )
            {
                pHdFtFdoa = new WW8PLCFspecial( pTblSt, pWwFib->fcPlcfspaHdr,
                    pWwFib->lcbPlcfspaHdr, 26 );
            }
            // PLCF fuer TextBox-Break-Deskriptoren im Maintext
            if( pWwFib->fcPlcftxbxBkd && pWwFib->lcbPlcftxbxBkd )
            {
                pMainTxbxBkd = new WW8PLCFspecial( pTblSt,
                    pWwFib->fcPlcftxbxBkd, pWwFib->lcbPlcftxbxBkd, 0);
            }
            // PLCF fuer TextBox-Break-Deskriptoren im Header-/Footer-Bereich
            if( pWwFib->fcPlcfHdrtxbxBkd && pWwFib->lcbPlcfHdrtxbxBkd )
            {
                pHdFtTxbxBkd = new WW8PLCFspecial( pTblSt,
                    pWwFib->fcPlcfHdrtxbxBkd, pWwFib->lcbPlcfHdrtxbxBkd, 0);
            }
            // Sub table cp positions
            if (pWwFib->fcMagicTable && pWwFib->lcbMagicTable)
            {
                pMagicTables = new WW8PLCFspecial( pTblSt,
                    pWwFib->fcMagicTable, pWwFib->lcbMagicTable, 4);
            }
            break;
        default:
            ASSERT( !this, "Es wurde vergessen, nVersion zu kodieren!" );
            break;
	}

	// PLCF fuer TextBox-Stories im Maintext
	long nLenTxBxS = (8 > pWw8Fib->nVersion) ? 0 : 22;
	if( pWwFib->fcPlcftxbxTxt && pWwFib->lcbPlcftxbxTxt )
    {
		pMainTxbx = new WW8PLCFspecial( pTblSt, pWwFib->fcPlcftxbxTxt,
	        pWwFib->lcbPlcftxbxTxt, nLenTxBxS );
    }

	// PLCF fuer TextBox-Stories im Header-/Footer-Bereich
	if( pWwFib->fcPlcfHdrtxbxTxt && pWwFib->lcbPlcfHdrtxbxTxt )
    {
		pHdFtTxbx = new WW8PLCFspecial( pTblSt, pWwFib->fcPlcfHdrtxbxTxt,
	        pWwFib->lcbPlcfHdrtxbxTxt, nLenTxBxS );
    }

	pBook = new WW8PLCFx_Book(pTblSt, *pWwFib);
}

WW8ScannerBase::~WW8ScannerBase()
{
	DeletePieceTable();
	delete pPLCFx_PCDAttrs;
	delete pPLCFx_PCD;
	delete pPieceIter;
	delete pPiecePLCF;
	delete pBook;
	delete pFldEdnPLCF;
	delete pFldFtnPLCF;
	delete pFldAndPLCF;
	delete pFldHdFtPLCF;
	delete pFldPLCF;
	delete pFldTxbxPLCF;
	delete pFldTxbxHdFtPLCF;
	delete pEdnPLCF;
	delete pFtnPLCF;
	delete pAndPLCF;
	delete pSepPLCF;
	delete pPapPLCF;
	delete pChpPLCF;
	// vergessene Schaeflein
	delete pMainFdoa;
	delete pHdFtFdoa;
	delete pMainTxbx;
	delete pMainTxbxBkd;
	delete pHdFtTxbx;
	delete pHdFtTxbxBkd;
	delete pMagicTables;
}

//-----------------------------------------
//			Fields
//-----------------------------------------
static bool WW8SkipField(WW8PLCFspecial& rPLCF)
{
	void* pData;
	long nP;

	if (!rPLCF.Get(nP, pData))				// Ende des PLCFspecial ?
		return false;

	rPLCF++;

	if((((sal_uInt8*)pData)[0] & 0x1f ) != 0x13 )	// Kein Anfang ?
		return true;							// Bei Fehler nicht abbrechen

	if( !rPLCF.Get( nP, pData ) )
		return false;


	while((((sal_uInt8*)pData)[0] & 0x1f ) == 0x13 )
    {
        // immer noch neue (nested) Anfaenge ?
		WW8SkipField( rPLCF );				// nested Field im Beschreibungsteil
		if( !rPLCF.Get( nP, pData ) )
			return false;
	}

	if((((sal_uInt8*)pData)[0] & 0x1f ) == 0x14 )
    {

        // Field Separator ?
		rPLCF++;

		if( !rPLCF.Get( nP, pData ) )
			return false;

		while ((((sal_uInt8*)pData)[0] & 0x1f ) == 0x13)
        {
            // immer noch neue (nested) Anfaenge ?
			WW8SkipField( rPLCF );		    // nested Field im Resultatteil
			if( !rPLCF.Get( nP, pData ) )
				return false;
		}
	}
	rPLCF++;

	return true;
}



//-----------------------------------------


// WW8ReadPString liest einen Pascal-String ein und gibt ihn zurueck. Der
// Pascal- String hat am Ende ein \0, der aber im Laengenbyte nicht
// mitgezaehlt wird.  Der Speicher fuer den Pascalstring wird alloziert.
String WW8ReadPString(SvStream& rStrm, rtl_TextEncoding eEnc,
    bool bAtEndSeekRel1)
{
    ByteString aByteStr;
	sal_uInt8 b;
	rStrm >> b;

    if (b)
    {
	    // Alloc methode automatically sets Zero at the end
	    sal_Char*  pByteData = aByteStr.AllocBuffer( b );

	    sal_uLong nWasRead = rStrm.Read( pByteData, b );
	    if( nWasRead != b )
		    aByteStr.ReleaseBufferAccess(static_cast<xub_StrLen>(nWasRead));
    }

    if( bAtEndSeekRel1 )
        rStrm.SeekRel( 1 );	// ueberspringe das Null-Byte am Ende.


	return String( aByteStr, eEnc );
}

String WW8Read_xstz(SvStream& rStrm, sal_uInt16 nChars, bool bAtEndSeekRel1)
{
	sal_uInt16 b;

	if( nChars )
		b = nChars;
	else
		rStrm >> b;

	String aStr;
    if (b)
    {
        // Alloc methode automatically sets Zero at the end
	    sal_Unicode* pData = aStr.AllocBuffer( b );

	    sal_uLong nWasRead = rStrm.Read( (sal_Char*)pData, b * 2 );
	    if( nWasRead != static_cast<sal_uLong>(b*2) )
        {
		    b = static_cast<sal_uInt16>(nWasRead / 2);
		    aStr.ReleaseBufferAccess( b );
		    pData = aStr.GetBufferAccess();
        }

#ifdef OSL_BIGENDIAN
	    sal_uLong n;
	    sal_Unicode *pWork;
	    for( n = 0, pWork = pData; n < b; ++n, ++pWork )
    	    *pWork = SWAPSHORT( *pWork );
#endif // ifdef OSL_BIGENDIAN
    }

    if( bAtEndSeekRel1 )
        rStrm.SeekRel( 2 );	// ueberspringe das Null-Character am Ende.

	return aStr;
}

static sal_uLong SafeReadString(ByteString &rStr,sal_uInt16 nLen,SvStream &rStrm)
{
    sal_uLong nWasRead=0;
    if (nLen)
    {
        nWasRead = rStrm.Read( rStr.AllocBuffer( nLen ), nLen);
        if( nWasRead != nLen )
            rStr.ReleaseBufferAccess(static_cast<xub_StrLen>(nWasRead));
    }
    return nWasRead;
}

sal_uInt16 WW8ScannerBase::WW8ReadString( SvStream& rStrm, String& rStr,
    WW8_CP nAktStartCp, long nTotalLen, rtl_TextEncoding eEnc ) const
{
	// Klartext einlesen, der sich ueber mehrere Pieces erstrecken kann
	rStr.Erase();

	long nTotalRead = 0;
	WW8_CP nBehindTextCp = nAktStartCp + nTotalLen;
	WW8_CP nNextPieceCp	 = nBehindTextCp; // Initialisierung wichtig fuer Ver6
	do
    {
		bool bIsUnicode, bPosOk;
		WW8_FC fcAct = WW8Cp2Fc(nAktStartCp,&bIsUnicode,&nNextPieceCp,&bPosOk);

		// vermutlich uebers Dateiende hinaus gezielt, macht nix!
		if( !bPosOk )
            break;

		rStrm.Seek( fcAct );

		long nLen = ( (nNextPieceCp < nBehindTextCp) ? nNextPieceCp
            : nBehindTextCp ) - nAktStartCp;

		if( 0 >= nLen )
            break;

		if( nLen > USHRT_MAX - 1 )
			nLen = USHRT_MAX - 1;

		if( bIsUnicode )
			rStr.Append(WW8Read_xstz(rStrm, (sal_uInt16)nLen, false));
		else
		{
			// Alloc method automatically sets Zero at the end
			ByteString aByteStr;
            SafeReadString(aByteStr,(sal_uInt16)nLen,rStrm);
			rStr += String( aByteStr, eEnc );
		}
		nTotalRead  += nLen;
		nAktStartCp += nLen;
		if ( nTotalRead != rStr.Len() )
            break;
	}
	while( nTotalRead < nTotalLen );

	return rStr.Len();
}

//-----------------------------------------
// 				WW8PLCFspecial
//-----------------------------------------

// Bei nStartPos < 0 wird das erste Element des PLCFs genommen
WW8PLCFspecial::WW8PLCFspecial(SvStream* pSt, long nFilePos, long nPLCF,
    long nStruct, long nStartPos, bool bNoEnd)
    : nIdx(0), nStru(nStruct)
{
	nIMax = ( nPLCF - 4 ) / ( 4 + nStruct );
	// Pointer auf Pos- u. Struct-Array
	pPLCF_PosArray = new sal_Int32[ ( nPLCF + 3 ) / 4 ];

	long nOldPos = pSt->Tell();

	pSt->Seek( nFilePos );
	pSt->Read( pPLCF_PosArray, nPLCF );
#ifdef OSL_BIGENDIAN
	for( nIdx = 0; nIdx <= nIMax; nIdx++ )
		pPLCF_PosArray[nIdx] = SWAPLONG( pPLCF_PosArray[nIdx] );
	nIdx = 0;
#endif // OSL_BIGENDIAN
	if( bNoEnd )
        nIMax++;
	if( nStruct ) // Pointer auf Inhalts-Array
		pPLCF_Contents = (sal_uInt8*)&pPLCF_PosArray[nIMax + 1];
    else
		pPLCF_Contents = 0;							// kein Inhalt
	if( nStartPos >= 0 )
		SeekPos( nStartPos );

	pSt->Seek( nOldPos );
}

// WW8PLCFspecial::SeekPos() stellt den WW8PLCFspecial auf die Stelle nPos, wobei auch noch der
// Eintrag benutzt wird, der vor nPos beginnt und bis hinter nPos reicht.
// geeignet fuer normale Attribute. Allerdings wird der Attributanfang nicht
// auf die Position nPos korrigiert.
bool WW8PLCFspecial::SeekPos(long nP)
{
	if( nP < pPLCF_PosArray[0] )
	{
		nIdx = 0;
		return false;	// Not found: nP unterhalb kleinstem Eintrag
	}

	// Search from beginning?
	if( (1 > nIdx) || (nP < pPLCF_PosArray[ nIdx-1 ]) )
		nIdx = 1;

	long nI   = nIdx ? nIdx : 1;
	long nEnd = nIMax;

	for(int n = (1==nIdx ? 1 : 2); n; --n )
	{
		for( ; nI <=nEnd; ++nI)
		{									// Suchen mit um 1 erhoehtem Index
			if( nP < pPLCF_PosArray[nI] )
			{								// Position gefunden
				nIdx = nI - 1;				// nI - 1 ist der richtige Index
				return true;				// ... und fertig
			}
		}
		nI   = 1;
		nEnd = nIdx-1;
	}
	nIdx = nIMax;				// Nicht gefunden, groesser als alle Eintraege
	return false;
}

// WW8PLCFspecial::SeekPosExact() wie SeekPos(), aber es wird sichergestellt,
// dass kein Attribut angeschnitten wird, d.h. das naechste gelieferte
// Attribut beginnt auf oder hinter nPos. Wird benutzt fuer Felder +
// Bookmarks.
bool WW8PLCFspecial::SeekPosExact(long nP)
{
	if( nP < pPLCF_PosArray[0] )
	{
		nIdx = 0;
		return false;		// Not found: nP unterhalb kleinstem Eintrag
	}
	// Search from beginning?
	if( nP <=pPLCF_PosArray[nIdx] )
		nIdx = 0;

	long nI   = nIdx ? nIdx-1 : 0;
	long nEnd = nIMax;

	for(int n = (0==nIdx ? 1 : 2); n; --n )
	{
		for( ; nI < nEnd; ++nI)
		{
			if( nP <=pPLCF_PosArray[nI] )
			{							// Position gefunden
				nIdx = nI;				// nI     ist der richtige Index
				return true;			// ... und fertig
			}
		}
		nI   = 0;
		nEnd = nIdx;
	}
	nIdx = nIMax;				// Not found, groesser als alle Eintraege
	return false;
}

bool WW8PLCFspecial::Get(long& rPos, void*& rpValue) const
{
    return GetData( nIdx, rPos, rpValue );
}

bool WW8PLCFspecial::GetData(long nInIdx, long& rPos, void*& rpValue) const
{
	if ( nInIdx >= nIMax )
    {
		rPos = LONG_MAX;
	ASSERT( nPLCF, "WW8PLCF: nPLCF ist Null!" );

	nIMax = ( nPLCF - 4 ) / ( 4 + nStruct );

	ReadPLCF( pSt, nFilePos, nPLCF );

	if( nStartPos >= 0 )
		SeekPos( nStartPos );
}

// Ctor *nur* fuer Fkps
// Die letzten 2 Parameter sind fuer PLCF.Chpx und PLCF.Papx noetig.  ist ncpN
// != 0, dann wird ein unvollstaendiger PLCF vervollstaendigt.  Das ist bei
// WW6 bei Resourcenmangel und bei WordPad (W95) immer noetig.  Bei nStartPos
// < 0 wird das erste Element des PLCFs genommen
WW8PLCF::WW8PLCF( SvStream* pSt, long nFilePos, long nPLCF, long nStruct,
    long nStartPos, long nPN, long ncpN ) :nIdx( 0 ), nStru( nStruct )
{
	nIMax = ( nPLCF - 4 ) / ( 4 + nStruct );

	if( nIMax >= (long) ncpN )
		ReadPLCF( pSt, nFilePos, nPLCF );
	else
		GeneratePLCF( pSt, nPN, ncpN );

	if( nStartPos >= 0 )
		SeekPos( nStartPos );
}

void WW8PLCF::ReadPLCF( SvStream* pSt, long nFilePos, long nPLCF )
{
	// Pointer auf Pos-Array
	pPLCF_PosArray = new sal_Int32[ ( nPLCF + 3 ) / 4 ];

	long nOldPos = pSt->Tell();

	pSt->Seek( nFilePos );
	pSt->Read( pPLCF_PosArray, nPLCF );
#ifdef OSL_BIGENDIAN
	for( nIdx = 0; nIdx <= nIMax; nIdx++ )
        pPLCF_PosArray[nIdx] = SWAPLONG( pPLCF_PosArray[nIdx] );
	nIdx = 0;
#endif // OSL_BIGENDIAN
	// Pointer auf Inhalts-Array
	pPLCF_Contents = (sal_uInt8*)&pPLCF_PosArray[nIMax + 1];

	pSt->Seek( nOldPos );
}

void WW8PLCF::GeneratePLCF( SvStream* pSt, long nPN, long ncpN )
{
	ASSERT( nIMax < (long)ncpN, "Pcl.Fkp: Warum ist PLCF zu gross ?" );
	nIMax = ncpN;
	long nSiz = 6 * nIMax + 4;
	pPLCF_PosArray = new sal_Int32[ ( nSiz + 3 ) / 4 ];	// Pointer auf Pos-Array
	memset( pPLCF_PosArray, 0, (size_t)nSiz );

	sal_Int32 nFc;
	sal_uInt16 i;

	for( i = 0; i < ncpN; i++ ){		// Baue FC-Eintraege
		pSt->Seek( ( nPN + i ) << 9 );	// erster FC-Eintrag jedes Fkp
		*pSt >> nFc;
		pPLCF_PosArray[i] = nFc;
	}
	sal_uLong nLastFkpPos = ( ( nPN + nIMax - 1 ) << 9 );
	pSt->Seek( nLastFkpPos + 511 );		// Anz. Fkp-Eintraege des letzten Fkp
	sal_uInt8 nb;
	*pSt >> nb;
	pSt->Seek( nLastFkpPos + nb * 4 );	// letzer FC-Eintrag des letzten Fkp
	*pSt >> nFc;
	pPLCF_PosArray[nIMax] = nFc;		// Ende des letzten Fkp

	// Pointer auf Inhalts-Array
	pPLCF_Contents = (sal_uInt8*)&pPLCF_PosArray[nIMax + 1];
	sal_uInt8* p = pPLCF_Contents;

	for( i = 0; i < ncpN; i++ )			// Baue PNs
	{
		ShortToSVBT16(nPN + i, p);
		p+=2;
	}
}

bool WW8PLCF::SeekPos(long nPos)
{
	long nP = nPos;

	if( nP < pPLCF_PosArray[0] )
	{
		nIdx = 0;
		// Nicht gefunden: nPos unterhalb kleinstem Eintrag
		return false;
	}

	// Search from beginning?
	if( (1 > nIdx) || (nP < pPLCF_PosArray[ nIdx-1 ]) )
		nIdx = 1;

	long nI   = nIdx ? nIdx : 1;
	long nEnd = nIMax;

	for(int n = (1==nIdx ? 1 : 2); n; --n )
	{
		for( ; nI <=nEnd; ++nI)				// Suchen mit um 1 erhoehtem Index
		{
			if( nP < pPLCF_PosArray[nI] )	// Position gefunden
			{
				nIdx = nI - 1;				// nI - 1 ist der richtige Index
				return true;				// ... und fertig
			}
		}
		nI   = 1;
		nEnd = nIdx-1;
	}

	nIdx = nIMax;				// Nicht gefunden, groesser als alle Eintraege
	return false;
}

bool WW8PLCF::Get(long& rStart, long& rEnd, void*& rpValue) const
{
	if ( nIdx >= nIMax )
	{
		rStart = rEnd = LONG_MAX;
		return false;
	}
	rStart = pPLCF_PosArray[ nIdx ];
	rEnd   = pPLCF_PosArray[ nIdx + 1 ];
	rpValue = (void*)&pPLCF_Contents[nIdx * nStru];
	return true;
}

long WW8PLCF::Where() const
{
	if ( nIdx >= nIMax )
		return LONG_MAX;

	return pPLCF_PosArray[nIdx];
}

//-----------------------------------------
// 				WW8PLCFpcd
//-----------------------------------------

WW8PLCFpcd::WW8PLCFpcd( SvStream* pSt, long nFilePos, long nPLCF, long nStruct )
    :nStru( nStruct )
{
	nIMax = ( nPLCF - 4 ) / ( 4 + nStruct );
	pPLCF_PosArray = new sal_Int32[ ( nPLCF + 3 ) / 4 ];	// Pointer auf Pos-Array

	long nOldPos = pSt->Tell();

	pSt->Seek( nFilePos );
	pSt->Read( pPLCF_PosArray, nPLCF );
#ifdef OSL_BIGENDIAN
    for( long nI = 0; nI <= nIMax; nI++ )
      pPLCF_PosArray[nI] = SWAPLONG( pPLCF_PosArray[nI] );
#endif // OSL_BIGENDIAN

	// Pointer auf Inhalts-Array
	pPLCF_Contents = (sal_uInt8*)&pPLCF_PosArray[nIMax + 1];

	pSt->Seek( nOldPos );
}

// Bei nStartPos < 0 wird das erste Element des PLCFs genommen
WW8PLCFpcd_Iter::WW8PLCFpcd_Iter( WW8PLCFpcd& rPLCFpcd, long nStartPos )
    :rPLCF( rPLCFpcd ), nIdx( 0 )
{
	if( nStartPos >= 0 )
		SeekPos( nStartPos );
}

bool WW8PLCFpcd_Iter::SeekPos(long nPos)
{
	long nP = nPos;

	if( nP < rPLCF.pPLCF_PosArray[0] )
	{
		nIdx = 0;
		return false;		// Nicht gefunden: nPos unterhalb kleinstem Eintrag
	}
	// Search from beginning?
	if( (1 > nIdx) || (nP < rPLCF.pPLCF_PosArray[ nIdx-1 ]) )
		nIdx = 1;

	long nI   = nIdx ? nIdx : 1;
	long nEnd = rPLCF.nIMax;

	for(int n = (1==nIdx ? 1 : 2); n; --n )
	{
		for( ; nI <=nEnd; ++nI)
		{                               // Suchen mit um 1 erhoehtem Index
			if( nP < rPLCF.pPLCF_PosArray[nI] )
			{                           // Position gefunden
				nIdx = nI - 1;          // nI - 1 ist der richtige Index
				return true;            // ... und fertig
			}
		}
		nI   = 1;
		nEnd = nIdx-1;
	}
	nIdx = rPLCF.nIMax;			// Nicht gefunden, groesser als alle Eintraege
	return false;
}

bool WW8PLCFpcd_Iter::Get(long& rStart, long& rEnd, void*& rpValue) const
{
	if( nIdx >= rPLCF.nIMax )
	{
		rStart = rEnd = LONG_MAX;
		return false;
	}
	rStart = rPLCF.pPLCF_PosArray[nIdx];
	rEnd = rPLCF.pPLCF_PosArray[nIdx + 1];
	rpValue = (void*)&rPLCF.pPLCF_Contents[nIdx * rPLCF.nStru];
	return true;
}

long WW8PLCFpcd_Iter::Where() const
{
	if ( nIdx >= rPLCF.nIMax )
		return LONG_MAX;

	return rPLCF.pPLCF_PosArray[nIdx];
}

//-----------------------------------------
bool WW8PLCFx_Fc_FKP::WW8Fkp::Entry::operator<
    (const WW8PLCFx_Fc_FKP::WW8Fkp::Entry& rSecond) const
{
    return (mnFC < rSecond.mnFC);
}

WW8PLCFx_Fc_FKP::WW8Fkp::WW8Fkp(sal_uInt8 nFibVer, SvStream* pSt, SvStream* pDataSt,
    long _nFilePos, long nItemSiz, ePLCFT ePl, WW8_FC nStartFc)
    : nItemSize(nItemSiz), nFilePos(_nFilePos),  nIdx(0), ePLCF(ePl),
    maSprmParser(nFibVer)
{
	long nOldPos = pSt->Tell();

	pSt->Seek(nFilePos);
	pSt->Read(maRawData, 512);
	nIMax = maRawData[511];

    sal_uInt8 *pStart = maRawData;
    // Pointer to Offset-Location in maRawData
    sal_uInt8* pOfs = maRawData + (nIMax + 1) * 4;

	for (nIdx = 0; nIdx < nIMax; ++nIdx)
	{
		sal_uInt16 nOfs = (*(pOfs + nIdx * nItemSize)) * 2;
        Entry aEntry(Get_Long(pStart));

		if (nOfs)
		{
			switch (ePLCF)
			{
                case CHP:
                    aEntry.mnLen  = maRawData[nOfs];
                    aEntry.mpData = maRawData + nOfs + 1;
                    break;

                    aEntry.mnIStd = SVBT16ToShort(maRawData+nOfs+1+nDelta);

                    aEntry.mpData = maRawData + nOfs + 3+ nDelta;

                    sal_uInt16 nSpId = maSprmParser.GetSprmId(aEntry.mpData);

                    if (0x6645 == nSpId || 0x6646 == nSpId)
                    {
                        aEntry.mnLen *= 2;
                        aEntry.mnLen -= 2;
                    }
                    break;
			}
		}

        maEntries.push_back(aEntry);
	}

    //one more FC than grrpl entries
    maEntries.push_back(Entry(Get_Long(pStart)));

    //#104773#, we expect them sorted, but it appears possible
    //for them to arrive unsorted
    std::sort(maEntries.begin(), maEntries.end());

	nIdx = 0;

	if (nStartFc >= 0)
		SeekPos(nStartFc);

	pSt->Seek(nOldPos);
}

WW8PLCFx_Fc_FKP::WW8Fkp::Entry::Entry(const Entry &rEntry)
    : mnFC(rEntry.mnFC), mnLen(rEntry.mnLen), mnIStd(rEntry.mnIStd),
    mbMustDelete(rEntry.mbMustDelete)
{
    if (mbMustDelete)
    {
        mpData = new sal_uInt8[mnLen];
        memcpy(mpData, rEntry.mpData, mnLen);
    }
    else
        mpData = rEntry.mpData;
}

WW8PLCFx_Fc_FKP::WW8Fkp::Entry&
    WW8PLCFx_Fc_FKP::WW8Fkp::Entry::operator=(const Entry &rEntry)
{
    if (mbMustDelete)
        delete[] mpData;

    mnFC = rEntry.mnFC;
    mnLen = rEntry.mnLen;
    mnIStd = rEntry.mnIStd;
    mbMustDelete = rEntry.mbMustDelete;

    if (mbMustDelete)
    {
        mpData = new sal_uInt8[mnLen];
        memcpy(mpData, rEntry.mpData, mnLen);
    }
    else
        mpData = rEntry.mpData;
    return *this;
}

WW8PLCFx_Fc_FKP::WW8Fkp::Entry::~Entry()
{
    if (mbMustDelete)
        delete[] mpData;
}

void WW8PLCFx_Fc_FKP::WW8Fkp::Reset(WW8_FC nFc)
{
    SetIdx(0);
    if (nFc >= 0)
        SeekPos(nFc);
}

bool WW8PLCFx_Fc_FKP::WW8Fkp::SeekPos(WW8_FC nFc)
{
	if (nFc < maEntries[0].mnFC)
	{
		nIdx = 0;
		return false;		// Nicht gefunden: nPos unterhalb kleinstem Eintrag
	}
	// Search from beginning?
	if( (1 > nIdx) || (nFc < maEntries[nIdx-1].mnFC) )
		nIdx = 1;

	long nI   = nIdx ? nIdx : 1;
	long nEnd = nIMax;

	for(int n = (1==nIdx ? 1 : 2); n; --n )
	{
		for( ; nI <=nEnd; ++nI)
		{                               // Suchen mit um 1 erhoehtem Index
			if (nFc < maEntries[nI].mnFC)
			{                           // Position gefunden
				nIdx = nI - 1;          // nI - 1 ist der richtige Index
				return true;            // ... und fertig
			}
		}
		nI   = 1;
		nEnd = nIdx-1;
	}
	nIdx = nIMax;				// Nicht gefunden, groesser als alle Eintraege
	return false;
}

sal_uInt8* WW8PLCFx_Fc_FKP::WW8Fkp::Get( WW8_FC& rStart, WW8_FC& rEnd, long& rLen )
    const
{
	rLen = 0;

	if( nIdx >= nIMax )
    {
		rStart = LONG_MAX;
		return 0;
	}

	rStart = maEntries[nIdx].mnFC;
	rEnd   = maEntries[nIdx + 1].mnFC;

	sal_uInt8* pSprms = GetLenAndIStdAndSprms( rLen );
	return pSprms;
}

void WW8PLCFx_Fc_FKP::WW8Fkp::SetIdx( sal_uLong nI )
{
	if( nI < nIMax)
        nIdx = (short)nI;
}

sal_uInt8* WW8PLCFx_Fc_FKP::WW8Fkp::GetLenAndIStdAndSprms(long& rLen) const
{
    rLen = maEntries[nIdx].mnLen;
    return maEntries[nIdx].mpData;
}

const sal_uInt8* WW8PLCFx_Fc_FKP::WW8Fkp::HasSprm( sal_uInt16 nId )
{
	if( nIdx >= nIMax )
		return 0;

	long nLen;
	sal_uInt8* pSprms = GetLenAndIStdAndSprms( nLen );

	WW8SprmIter aIter(pSprms, nLen, maSprmParser);
	return aIter.FindSprm(nId);
}

bool WW8PLCFx_Fc_FKP::WW8Fkp::HasSprm(sal_uInt16 nId,
    std::vector<const sal_uInt8 *> &rResult)
{
    if (nIdx >= nIMax)
       return false;

    long nLen;
    sal_uInt8* pSprms = GetLenAndIStdAndSprms( nLen );

    WW8SprmIter aIter(pSprms, nLen, maSprmParser);

    while(aIter.GetSprms())
    {
        if (aIter.GetAktId() == nId)
            rResult.push_back(aIter.GetAktParams());
        aIter++;
    };
    return !rResult.empty();
}

//-----------------------------------------
void WW8PLCFx::GetSprms( WW8PLCFxDesc* p )
{
	ASSERT( !this, "Falsches GetSprms gerufen" );
	p->nStartPos = p->nEndPos = LONG_MAX;
	p->pMemPos = 0;
	p->nSprmsLen = 0;
	p->bRealLineEnd = false;
	return;
}

long WW8PLCFx::GetNoSprms( long& rStart, long& rEnd, long& rLen )
{
	ASSERT( !this, "Falsches GetNoSprms gerufen" );
	rStart = rEnd = LONG_MAX;
	rLen = 0;
	return 0;
}

// ...Idx2: Default: ignorieren
sal_uLong WW8PLCFx::GetIdx2() const
{
	return 0;
}

void WW8PLCFx::SetIdx2(sal_uLong )
{
}


//-----------------------------------------
bool WW8PLCFx_Fc_FKP::NewFkp()
{
	long nPLCFStart, nPLCFEnd;
	void* pPage;

	static const int WW8FkpSizeTabVer6[ PLCF_END ] =
    {
	    1,  7, 0 /*, 0, 0, 0*/
    };
	static const int WW8FkpSizeTabVer8[ PLCF_END ] =
    {
	    1, 13, 0 /*, 0, 0, 0*/
    };
	const int* pFkpSizeTab;
	switch (GetVersion())
	{
        case 6:
        case 7:
            pFkpSizeTab = WW8FkpSizeTabVer6;
            break;
        case 8:
            pFkpSizeTab = WW8FkpSizeTabVer8;
            break;
        default:
            // Programm-Fehler!
            ASSERT( !this, "Es wurde vergessen, nVersion zu kodieren!" );
            return false;
	}

	if (!pPLCF->Get( nPLCFStart, nPLCFEnd, pPage ))
	{
        pFkp = 0;
		return false;							// PLCF fertig abgearbeitet
	}
	(*pPLCF)++;
	long nPo = SVBT16ToShort( (sal_uInt8 *)pPage );
	nPo <<= 9;									// shift als LONG

	long nAktFkpFilePos = pFkp ? pFkp->GetFilePos() : -1;
	if (nAktFkpFilePos == nPo)
        pFkp->Reset(GetStartFc()); // #79464# //
    else
	{
        myiter aIter =
            std::find_if(maFkpCache.begin(), maFkpCache.end(), SamePos(nPo));
        if (aIter != maFkpCache.end())
        {
            pFkp = *aIter;
            pFkp->Reset(GetStartFc());
        }
        else if ((pFkp = new WW8Fkp(GetVersion(), pFKPStrm, pDataStrm, nPo,
            pFkpSizeTab[ ePLCF ], ePLCF, GetStartFc())))
        {
            maFkpCache.push_back(pFkp);

            if (maFkpCache.size() > eMaxCache)
            {
                delete maFkpCache.front();
                maFkpCache.pop_front();
            }
        }
	}

	SetStartFc( -1 );									// Nur das erste Mal
	return true;
}


WW8PLCFx_Fc_FKP::~WW8PLCFx_Fc_FKP()
{
    myiter aEnd = maFkpCache.end();
    for (myiter aIter = maFkpCache.begin(); aIter != aEnd; ++aIter)
        delete *aIter;
	delete pPLCF;
    delete pPCDAttrs;
}

sal_uLong WW8PLCFx_Fc_FKP::GetIdx() const
{
	sal_uLong u = pPLCF->GetIdx() << 8;
	if (pFkp)
		u |= pFkp->GetIdx();
	return u;
}

void WW8PLCFx_Fc_FKP::SetIdx( sal_uLong nIdx )
{
	if( !( nIdx & 0xffffff00L ) )
	{
		pPLCF->SetIdx( nIdx >> 8 );
        pFkp = 0;
	}
	else
	{									//Es gab einen Fkp
		//Lese PLCF um 1 Pos zurueck, um die Adresse des Fkp wiederzubekommen
		pPLCF->SetIdx( ( nIdx >> 8 ) - 1 );
		if ( NewFkp() )					    // und lese Fkp wieder ein
			pFkp->SetIdx( nIdx & 0xff );	// Dann stelle Fkp-Pos wieder ein
	}
}

bool WW8PLCFx_Fc_FKP::SeekPos(WW8_FC nFcPos)
{
	// StartPos for next Where()
	SetStartFc( nFcPos );

	// find StartPos for next pPLCF->Get()
	bool bRet = pPLCF->SeekPos(nFcPos);

	// make FKP invalid?
	long nPLCFStart, nPLCFEnd;
	void* pPage;
	if( pFkp && pPLCF->Get( nPLCFStart, nPLCFEnd, pPage ) )
	{
		long nPo = SVBT16ToShort( (sal_uInt8 *)pPage );
		nPo <<= 9;											// shift als LONG
		if (nPo != pFkp->GetFilePos())
            pFkp = 0;
		else
			pFkp->SeekPos( nFcPos );
	}
	return bRet;
}


sal_uInt8* WW8PLCFx_Fc_FKP::GetSprmsAndPos(WW8_FC& rStart, WW8_FC& rEnd, long& rLen)
{
	rLen = 0; 								// Default
	rStart = rEnd = LONG_MAX;

	if( !pFkp )     // Fkp not there ?
    {
		if( !NewFkp() )
			return 0;
	}

	sal_uInt8* pPos = pFkp->Get( rStart, rEnd, rLen );
	if( rStart == LONG_MAX )    //Not found
		return 0;
	return pPos;
}

WW8PLCFx& WW8PLCFx_Fc_FKP::operator ++( int )
{
	if( !pFkp )
    {
		if( !NewFkp() )
			return *this;
	}

	(*pFkp)++;
	if( pFkp->Where() == LONG_MAX )
		NewFkp();

	return *this;
}

sal_uInt16 WW8PLCFx_Fc_FKP::GetIstd() const
{
	return pFkp ? pFkp->GetIstd() : 0xFFFF;
}

void WW8PLCFx_Fc_FKP::GetPCDSprms( WW8PLCFxDesc& rDesc )
{
	rDesc.pMemPos   = 0;
	rDesc.nSprmsLen = 0;
	if( pPCDAttrs )
	{
		if( !pFkp )
		{
			DBG_WARNING(
                "+Problem: GetPCDSprms: NewFkp necessary (not possible!)" );
			if( !NewFkp() )
				return;
		}
		pPCDAttrs->GetSprms(&rDesc);
	}
}

const sal_uInt8* WW8PLCFx_Fc_FKP::HasSprm( sal_uInt16 nId )
{
    // const waere schoener, aber dafuer muesste NewFkp() ersetzt werden oder
    // wegfallen
	if( !pFkp )
	{
		DBG_WARNING( "+Motz: HasSprm: NewFkp noetig ( kein const moeglich )" );
		// Passiert bei BugDoc 31722
		if( !NewFkp() )
			return 0;
	}

	const sal_uInt8* pRes = pFkp->HasSprm( nId );

	if( !pRes )
	{
		WW8PLCFxDesc aDesc;
		GetPCDSprms( aDesc );

		if (aDesc.pMemPos)
		{
            WW8SprmIter aIter(aDesc.pMemPos, aDesc.nSprmsLen,
                pFkp->GetSprmParser());
            pRes = aIter.FindSprm(nId);
		}
	}

	return pRes;
}

bool WW8PLCFx_Fc_FKP::HasSprm(sal_uInt16 nId, std::vector<const sal_uInt8 *> &rResult)
{
    // const waere schoener, aber dafuer muesste NewFkp() ersetzt werden oder
    // wegfallen
    if (!pFkp)
    {
       DBG_WARNING( "+Motz: HasSprm: NewFkp noetig ( kein const moeglich )" );
       // Passiert bei BugDoc 31722
       if( !NewFkp() )
           return 0;
    }

    pFkp->HasSprm(nId, rResult);

    WW8PLCFxDesc aDesc;
    GetPCDSprms( aDesc );

    if (aDesc.pMemPos)
    {
        WW8SprmIter aIter(aDesc.pMemPos, aDesc.nSprmsLen,
            pFkp->GetSprmParser());
        while(aIter.GetSprms())
        {
            if (aIter.GetAktId() == nId)
                rResult.push_back(aIter.GetAktParams());
            aIter++;
        };
    }
    return !rResult.empty();
}

//-----------------------------------------

WW8PLCFx_Cp_FKP::WW8PLCFx_Cp_FKP( SvStream* pSt, SvStream* pTblSt,
    SvStream* pDataSt, const WW8ScannerBase& rBase, ePLCFT ePl )
    : WW8PLCFx_Fc_FKP(pSt, pTblSt, pDataSt, *rBase.pWw8Fib, ePl,
    rBase.WW8Cp2Fc(0)), rSBase(rBase), nAttrStart(-1), nAttrEnd(-1),
    bLineEnd(false),
    bComplex( (7 < rBase.pWw8Fib->nVersion) || (0 != rBase.pWw8Fib->fComplex) )
{
	ResetAttrStartEnd();

	pPcd = rSBase.pPiecePLCF ? new WW8PLCFx_PCD( rBase.pWw8Fib->nVersion,
        rBase.pPiecePLCF, 0, ((6 == GetVersion()) || (7 == GetVersion())) )
        : 0;

    /*
    Make a copy of the piece attributes for so that the calls to HasSprm on a
    Fc_FKP will be able to take into account the current piece attributes,
    despite the fact that such attributes can only be found through a cp based
    mechanism.
    */
    if (pPcd)
    {
        pPCDAttrs = rSBase.pPLCFx_PCDAttrs ? new WW8PLCFx_PCDAttrs(
            rSBase.pWw8Fib->nVersion, pPcd, &rSBase) : 0;
    }

    pPieceIter = rSBase.pPieceIter;
}

WW8PLCFx_Cp_FKP::~WW8PLCFx_Cp_FKP()
{
	delete pPcd;
}

void WW8PLCFx_Cp_FKP::ResetAttrStartEnd()
{
    nAttrStart = -1;
    nAttrEnd   = -1;
    bLineEnd   = false;
}

sal_uLong WW8PLCFx_Cp_FKP::GetPCDIMax() const
{
	return pPcd ? pPcd->GetIMax() : 0;
}

sal_uLong WW8PLCFx_Cp_FKP::GetPCDIdx() const
{
	return pPcd ? pPcd->GetIdx() : 0;
}

void WW8PLCFx_Cp_FKP::SetPCDIdx( sal_uLong nIdx )
{
	if( pPcd )
		pPcd->SetIdx( nIdx );
}

bool WW8PLCFx_Cp_FKP::SeekPos(WW8_CP nCpPos)
{
	if( pPcd )	// Complex
	{
		if( !pPcd->SeekPos( nCpPos ) )	// Piece setzen
			return false;
        if (pPCDAttrs && !pPCDAttrs->GetIter()->SeekPos(nCpPos))
            return false;
		return WW8PLCFx_Fc_FKP::SeekPos(pPcd->AktPieceStartCp2Fc(nCpPos));
	}
									// KEINE Piece-Table !!!
	return WW8PLCFx_Fc_FKP::SeekPos( rSBase.WW8Cp2Fc(nCpPos) );
}

WW8_CP WW8PLCFx_Cp_FKP::Where()
{
	WW8_FC nFc = WW8PLCFx_Fc_FKP::Where();
	if( pPcd )
		return pPcd->AktPieceStartFc2Cp( nFc );	// Piece ermitteln
	return rSBase.WW8Fc2Cp( nFc );		// KEINE Piece-Table !!!
}

void WW8PLCFx_Cp_FKP::GetSprms(WW8PLCFxDesc* p)
{
	WW8_CP nOrigCp = p->nStartPos;

    if (!GetDirty())        //Normal case
    {
        p->pMemPos = WW8PLCFx_Fc_FKP::GetSprmsAndPos(p->nStartPos, p->nEndPos,
            p->nSprmsLen);
    }
    else
    {
        /*
        #93702#
        For the odd case where we have a location in a fastsaved file which
        does not have an entry in the FKP, perhaps its para end is in the next
        piece, or perhaps the cp just doesn't exist at all in this document.
        AdvSprm doesn't know so it sets the PLCF as dirty and we figure out
        in this method what the situation is

        It doesn't exist then the piece iterator will not be able to find it.
        Otherwise our cool fastsave algorithm can be brought to bear on the
        problem.
        */
        sal_uLong nOldPos = pPieceIter->GetIdx();
        bool bOk = pPieceIter->SeekPos(nOrigCp);
        pPieceIter->SetIdx( nOldPos );
        if (!bOk)
            return;
    }

	if( pPcd )	// Piece-Table vorhanden !!!
	{
		// Init ( noch kein ++ gerufen )
		if( (nAttrStart >  nAttrEnd) || (nAttrStart == -1) )
		{
			p->bRealLineEnd = (ePLCF == PAP);

			if ( ((ePLCF == PAP ) || (ePLCF == CHP)) && (nOrigCp != LONG_MAX) )
			{
                bool bIsUnicode=false;
				/*
				To find the end of a paragraph for a character in a
				complex format file.

				It is necessary to know the piece that contains the
				character and the FC assigned to the character.
				*/

                //We set the piece iterator to the piece that contains the
                //character, now we have the correct piece for this character
				sal_uLong nOldPos = pPieceIter->GetIdx();
				p->nStartPos = nOrigCp;
				pPieceIter->SeekPos( p->nStartPos);

                //This is the FC assigned to the character, but we already
                //have the result of the next stage, so we can skip this step
				//WW8_FC nStartFc = rSBase.WW8Cp2Fc(p->nStartPos, &bIsUnicode);

				/*
                Using the FC of the character, first search the FKP that
                describes the character to find the smallest FC in the rgfc
                that is larger than the character FC.
				*/
                //But the search has already been done, the next largest FC is
                //p->nEndPos.
				WW8_FC nOldEndPos = p->nEndPos;

				/*
                If the FC found in the FKP is less than or equal to the limit
                FC of the piece, the end of the paragraph that contains the
                character is at the FKP FC minus 1.
				*/
				long nCpStart, nCpEnd;
				void* pData;
				pPieceIter->Get(nCpStart, nCpEnd, pData);

				WW8_FC nLimitFC = SVBT32ToUInt32( ((WW8_PCD*)pData)->fc );
				WW8_FC nBeginLimitFC = nLimitFC;
				if( 8 <= GetVersion() )
				{
					nBeginLimitFC =
						WW8PLCFx_PCD::TransformPieceAddress(nLimitFC,
						bIsUnicode);
				}
				nLimitFC = nBeginLimitFC +
					(nCpEnd - nCpStart) * (bIsUnicode ? 2 : 1);

				if (nOldEndPos <= nLimitFC)
				{
					p->nEndPos = nCpEnd -
						(nLimitFC-nOldEndPos) / (bIsUnicode ? 2 : 1);
				}
				else
				{
					if (ePLCF == CHP)
						p->nEndPos = nCpEnd;
					else
					{
						/*
						If the FKP FC that was found was greater than the FC
						of the end of the piece, scan piece by piece toward
						the end of the document until a piece is found that
						contains a	paragraph end mark.
						*/

						/*
						It's possible to check if a piece contains a paragraph
						mark by using the FC of the beginning of the piece to
						search in the FKPs for the smallest FC in the FKP rgfc
						that is greater than the FC of the beginning of the
						piece. If the FC found is less than or equal to the
						limit FC of the piece, then the character that ends
						the paragraph is the character immediately before the
						FKP fc
						*/

						(*pPieceIter)++;

						for (;pPieceIter->GetIdx() < pPieceIter->GetIMax();
							(*pPieceIter)++)
						{
							if( !pPieceIter->Get( nCpStart, nCpEnd, pData ) )
							{
								ASSERT( !this, "piece iter broken!" );
								break;
							}
							bIsUnicode = false;
							sal_Int32 nFcStart=SVBT32ToUInt32(((WW8_PCD*)pData)->fc);

							if( 8 <= GetVersion() )
							{
								nFcStart =
									WW8PLCFx_PCD::TransformPieceAddress(
									nFcStart,bIsUnicode );
							}
							nLimitFC = nFcStart + (nCpEnd - nCpStart) *
								(bIsUnicode ? 2 : 1);

							//if it doesn't exist, skip it
							if (!SeekPos(nCpStart))
								continue;

							WW8_FC nOne,nSmallest;
							p->pMemPos = WW8PLCFx_Fc_FKP::GetSprmsAndPos(nOne,
                                nSmallest, p->nSprmsLen);

							if (nSmallest <= nLimitFC)
							{
								p->nEndPos = nCpEnd -
									(nLimitFC-nSmallest) / (bIsUnicode ? 2 : 1);
								break;
							}
						}
					}
				}
				pPieceIter->SetIdx( nOldPos );
			}
			else
				pPcd->AktPieceFc2Cp( p->nStartPos, p->nEndPos,&rSBase );
		}
		else
		{
			p->nStartPos = nAttrStart;
			p->nEndPos = nAttrEnd;
			p->bRealLineEnd = bLineEnd;
		}
	}
	else		// KEINE Piece-Table !!!
	{
		p->nStartPos = rSBase.WW8Fc2Cp( p->nStartPos );
		p->nEndPos   = rSBase.WW8Fc2Cp( p->nEndPos );
		p->bRealLineEnd = ePLCF == PAP;
	}
}

WW8PLCFx& WW8PLCFx_Cp_FKP::operator ++( int )
{
	WW8PLCFx_Fc_FKP::operator ++( 0 );
    // !pPcd: Notbremse
	if ( !bComplex || !pPcd )
        return *this;

	if( GetPCDIdx() >= GetPCDIMax() )			// End of PLCF
	{
		nAttrStart = nAttrEnd = LONG_MAX;
		return *this;
	}

	long nFkpLen;								// Fkp-Eintrag
	// Fkp-Eintrag holen
	WW8PLCFx_Fc_FKP::GetSprmsAndPos(nAttrStart, nAttrEnd, nFkpLen);

	pPcd->AktPieceFc2Cp( nAttrStart, nAttrEnd, &rSBase );
	bLineEnd = (ePLCF == PAP);
	return *this;
}

//-----------------------------------------
//-----------------------------------------

WW8PLCFx_SEPX::WW8PLCFx_SEPX(SvStream* pSt, SvStream* pTblSt,
    const WW8Fib& rFib, WW8_CP nStartCp)
    : WW8PLCFx(rFib.nVersion, true), maSprmParser(rFib.nVersion), pStrm(pSt),
    nArrMax(256), nSprmSiz(0)
{
	pPLCF =   rFib.lcbPlcfsed
			? new WW8PLCF(pTblSt, rFib.fcPlcfsed, rFib.lcbPlcfsed, 12, nStartCp)
			: 0;

	pSprms = new sal_uInt8[nArrMax];		// maximum length
}

WW8PLCFx_SEPX::~WW8PLCFx_SEPX()
{
	delete pPLCF;
	delete[] pSprms;
}

sal_uLong WW8PLCFx_SEPX::GetIdx() const
{
	return pPLCF ? pPLCF->GetIdx() : 0;
}

void WW8PLCFx_SEPX::SetIdx( sal_uLong nIdx )
{
	if( pPLCF ) pPLCF->SetIdx( nIdx );
}

bool WW8PLCFx_SEPX::SeekPos(WW8_CP nCpPos)
{
	return pPLCF ? pPLCF->SeekPos( nCpPos ) : 0;
}

WW8_CP WW8PLCFx_SEPX::Where()
{
	return pPLCF ? pPLCF->Where() : 0;
}

void WW8PLCFx_SEPX::GetSprms(WW8PLCFxDesc* p)
{
	if( !pPLCF ) return;

	void* pData;

	p->bRealLineEnd = false;
	if (!pPLCF->Get( p->nStartPos, p->nEndPos, pData ))
	{
		p->nStartPos = p->nEndPos = LONG_MAX;		// PLCF fertig abgearbeitet
		p->pMemPos = 0;
        p->nSprmsLen = 0;
	}
	else
	{
		long nPo =  SVBT32ToUInt32( (sal_uInt8*)pData+2 );
		if (nPo == -1L)
		{
			pStrm->Seek( nPo );
			pStrm->Read( pSprms, nSprmSiz );		// read Sprms

			p->nSprmsLen = nSprmSiz;
			p->pMemPos = pSprms;					// return Position
		}
	}
}

WW8PLCFx& WW8PLCFx_SEPX::operator ++( int )
{
	if( pPLCF )
		(*pPLCF)++;
	return *this;
}

const sal_uInt8* WW8PLCFx_SEPX::HasSprm( sal_uInt16 nId ) const
{
	return HasSprm( nId, pSprms, nSprmSiz);
}

const sal_uInt8* WW8PLCFx_SEPX::HasSprm( sal_uInt16 nId, const sal_uInt8*  pOtherSprms,
    long nOtherSprmSiz ) const
{
    const sal_uInt8 *pRet = 0;
	if (pPLCF)
    {
        WW8SprmIter aIter(pOtherSprms, nOtherSprmSiz, maSprmParser);
        pRet = aIter.FindSprm(nId);
    }
    return pRet;
}

bool WW8PLCFx_SEPX::Find4Sprms(sal_uInt16 nId1,sal_uInt16 nId2,sal_uInt16 nId3,sal_uInt16 nId4,
    sal_uInt8*& p1, sal_uInt8*& p2, sal_uInt8*& p3, sal_uInt8*& p4) const
{
	if( !pPLCF )
        return 0;

	bool bFound = false;
	p1 = 0;
	p2 = 0;
	p3 = 0;
	p4 = 0;

	sal_uInt8* pSp = pSprms;
	sal_uInt16 i=0;
	while (i + maSprmParser.MinSprmLen() <= nSprmSiz)
	{
		// Sprm gefunden?
		sal_uInt16 nAktId = maSprmParser.GetSprmId(pSp);
		bool bOk = true;
		if( nAktId  == nId1 )
			p1 = pSp + maSprmParser.DistanceToData(nId1);
		else if( nAktId  == nId2 )
			p2 = pSp + maSprmParser.DistanceToData(nId2);
		else if( nAktId  == nId3 )
			p3 = pSp + maSprmParser.DistanceToData(nId3);
		else if( nAktId  == nId4 )
			p4 = pSp + maSprmParser.DistanceToData(nId4);
		else
			bOk = false;
		bFound |= bOk;
		// erhoehe Zeiger, so dass er auf naechsten Sprm zeigt
		sal_uInt16 x = maSprmParser.GetSprmSize(nAktId, pSp);
		i += x;
		pSp += x;
	}
	return bFound;
}

const sal_uInt8* WW8PLCFx_SEPX::HasSprm( sal_uInt16 nId, sal_uInt8 n2nd ) const
{
	if( !pPLCF )
        return 0;

	sal_uInt8* pSp = pSprms;

	sal_uInt16 i=0;
	while (i + maSprmParser.MinSprmLen() <= nSprmSiz)
	{
		// Sprm gefunden?
		sal_uInt16 nAktId = maSprmParser.GetSprmId(pSp);
		if (nAktId == nId)
        {
            sal_uInt8 *pRet = pSp + maSprmParser.DistanceToData(nId);
            if (*pRet == n2nd)
			    return pRet;
        }
		// erhoehe Zeiger, so dass er auf naechsten Sprm zeigt
		sal_uInt16 x = maSprmParser.GetSprmSize(nAktId, pSp);
		i += x;
		pSp += x;
	}

	return 0;	// Sprm nicht gefunden
}

//-----------------------------------------
WW8PLCFx_SubDoc::WW8PLCFx_SubDoc(SvStream* pSt, sal_uInt8 nVersion,
    WW8_CP nStartCp, long nFcRef, long nLenRef, long nFcTxt, long nLenTxt,
    long nStruct)
	: WW8PLCFx(nVersion, false), pRef(0), pTxt(0)
{
	if( nLenRef && nLenTxt )
	{
		pRef = new WW8PLCF( pSt, nFcRef, nLenRef, nStruct, nStartCp );
		pTxt = new WW8PLCF( pSt, nFcTxt, nLenTxt, 0, nStartCp );
	}
}

WW8PLCFx_SubDoc::~WW8PLCFx_SubDoc()
{
	delete pRef;
	delete pTxt;
}

sal_uLong WW8PLCFx_SubDoc::GetIdx() const
{
    // Wahrscheinlich pTxt... nicht noetig
	if( pRef )
		return ( pRef->GetIdx() << 16 | pTxt->GetIdx() );
	return 0;
}

void WW8PLCFx_SubDoc::SetIdx( sal_uLong nIdx )
{
	if( pRef )
	{
		pRef->SetIdx( nIdx >> 16 );
        // Wahrscheinlich pTxt... nicht noetig
		pTxt->SetIdx( nIdx & 0xFFFF );
	}
}

bool WW8PLCFx_SubDoc::SeekPos( WW8_CP nCpPos )
{
	return ( pRef ) ? pRef->SeekPos( nCpPos ) : false;
}


long WW8PLCFx_SubDoc::GetNoSprms( WW8_CP& rStart, long& rEnd, long& rLen )
{
	void* pData;
	long nSt, nE;
	rEnd = LONG_MAX;

	if ( !pRef )
	{
		rStart  = LONG_MAX;				// Es gibt keine Noten
		rLen = 0;
		return -1;
	}

	sal_uLong nNr = pRef->GetIdx();

	if (!pRef->Get( rStart, nE, pData ))
	{
		rStart = LONG_MAX;				// PLCF fertig abgearbeitet
		rLen = 0;
		return -1;
	}
	pTxt->SetIdx( nNr );

	if(!pTxt->Get( nSt, rLen, pData ))
	{
		rStart = LONG_MAX;				// PLCF fertig abgearbeitet
		rLen = 0;
		return -1;
	}

	rLen -= nSt;
	return nSt;
}

WW8PLCFx& WW8PLCFx_SubDoc::operator ++( int )
{
	if( pRef && pTxt )
	{
		(*pRef)++;
		(*pTxt)++;
	}
	return *this;
}

//-----------------------------------------
//			Felder
//-----------------------------------------

WW8PLCFx_FLD::WW8PLCFx_FLD( SvStream* pSt, const WW8Fib& rMyFib, short nType)
    : WW8PLCFx(rMyFib.nVersion, true), pPLCF(0), rFib(rMyFib)
{
	long nFc, nLen;

	switch( nType )
	{
	case MAN_HDFT:
        nFc = rFib.fcPlcffldHdr;
		nLen = rFib.lcbPlcffldHdr;
		break;
	case MAN_FTN:
        nFc = rFib.fcPlcffldFtn;
		nLen = rFib.lcbPlcffldFtn;
		break;
	case MAN_EDN:
        nFc = rFib.fcPlcffldEdn;
		nLen = rFib.lcbPlcffldEdn;
		break;
	case MAN_AND:
        nFc = rFib.fcPlcffldAtn;
		nLen = rFib.lcbPlcffldAtn;
		break;
	case MAN_TXBX:
        nFc = rFib.fcPlcffldTxbx;
		nLen = rFib.lcbPlcffldTxbx;
		break;
	case MAN_TXBX_HDFT:
        nFc = rFib.fcPlcffldHdrTxbx;
		nLen = rFib.lcbPlcffldHdrTxbx;
		break;
	default:
        nFc = rFib.fcPlcffldMom;
		nLen = rFib.lcbPlcffldMom;
		break;
	}

	if( nLen )
		pPLCF = new WW8PLCFspecial( pSt, nFc, nLen, 2 );
}

WW8PLCFx_FLD::~WW8PLCFx_FLD()
{
	delete pPLCF;
}

sal_uLong WW8PLCFx_FLD::GetIdx() const
{
	return pPLCF ? pPLCF->GetIdx() : 0;
}

void WW8PLCFx_FLD::SetIdx( sal_uLong nIdx )
{
	if( pPLCF )
		pPLCF->SetIdx( nIdx );
}

bool WW8PLCFx_FLD::SeekPos(WW8_CP nCpPos)
{
	return pPLCF ? pPLCF->SeekPosExact( nCpPos ) : false;
}

WW8_CP WW8PLCFx_FLD::Where()
{
	return pPLCF ? pPLCF->Where() : LONG_MAX;
}

bool WW8PLCFx_FLD::StartPosIsFieldStart()
{
    void* pData;
    long nTest;
    if (
         (!pPLCF || !pPLCF->Get(nTest, pData) ||
         ((((sal_uInt8*)pData)[0] & 0x1f) != 0x13))
       )
        return false;
    return true;
}

bool WW8PLCFx_FLD::EndPosIsFieldEnd(WW8_CP& nCP)
{
    bool bRet = false;

    if (pPLCF)
    {
        long n = pPLCF->GetIdx();

        (*pPLCF)++;

        void* pData;
        long nTest;
        if ( pPLCF->Get(nTest, pData) && ((((sal_uInt8*)pData)[0] & 0x1f) == 0x15) )
        {
            nCP = nTest;
            bRet = true;
        }

        pPLCF->SetIdx(n);
    }

    return bRet;
}

void WW8PLCFx_FLD::GetSprms(WW8PLCFxDesc* p)
{
    p->nStartPos = p->nEndPos = LONG_MAX;
    p->pMemPos = 0;
    p->nSprmsLen = 0;
    p->bRealLineEnd = false;

    p->nStartPos = nP;

    (*pPLCF)++;
    if (!pPLCF->Get(nP, pData))				// Ende des PLCFspecial ?
    {
        p->nStartPos = LONG_MAX;			// PLCF fertig abgearbeitet
        return;
    }

    p->nEndPos = nP;

    pPLCF->SetIdx(n);

	p->nCp2OrIdx = pPLCF->GetIdx();
}

WW8PLCFx& WW8PLCFx_FLD::operator ++( int )
{
    (*pPLCF)++;
	return *this;
}

bool WW8PLCFx_FLD::GetPara(long nIdx, WW8FieldDesc& rF)
{
	ASSERT( pPLCF, "Aufruf ohne Feld PLCFspecial" );
	if( !pPLCF )
		return false;

	long n = pPLCF->GetIdx();
	pPLCF->SetIdx(nIdx);

	bool bOk = WW8GetFieldPara(*pPLCF, rF);

	pPLCF->SetIdx(n);
	return bOk;
}

//-----------------------------------------
//		class WW8PLCF_Book
//-----------------------------------------

/*  to be optimized like this:    */
void WW8ReadSTTBF(bool bVer8, SvStream& rStrm, sal_uInt32 nStart, sal_Int32 nLen,
    sal_uInt16 nExtraLen, rtl_TextEncoding eCS, std::vector<String> &rArray,
    std::vector<String>* pExtraArray)
{
	sal_uLong nOldPos = rStrm.Tell();
	rStrm.Seek( nStart );

	sal_uInt16 nLen2;
	rStrm >> nLen2;	// bVer67: total length of structure
					// bVer8 : count of strings

	if( bVer8 )
	{
		sal_uInt16 nStrings;
		bool bUnicode = (0xFFFF == nLen2);
		if( bUnicode )
			rStrm >> nStrings;
		else
			nStrings = nLen2;

		rStrm >> nExtraLen;

		for( sal_uInt16 i=0; i < nStrings; i++ )
		{
			if( bUnicode )
			    rArray.push_back(WW8Read_xstz(rStrm, 0, false));
			else
			{
				sal_uInt8 nBChar;
				rStrm >> nBChar;
				ByteString aTmp;
                SafeReadString(aTmp,nBChar,rStrm);
				rArray.push_back(String(aTmp, eCS));
			}

			// Skip the extra data
			if( nExtraLen )
			{
				if (pExtraArray)
				{
					ByteString aTmp;
                    SafeReadString(aTmp,nExtraLen,rStrm);
					pExtraArray->push_back(String(aTmp, eCS));
                }
				else
					rStrm.SeekRel( nExtraLen );
			}
		}
	}
	else
	{
		sal_uInt8 nBChar;
		if( nLen2 != nLen )
		{
			ASSERT( nLen2 == nLen, "Fib length and read length are different" );
            if (nLen > USHRT_MAX)
                nLen = USHRT_MAX;
            else if (nLen < 2 )
                nLen = 2;
			nLen2 = static_cast<sal_uInt16>(nLen);
		}
		sal_uLong nRead = 0;
		for( nLen2 -= 2; nRead < nLen2;  )
		{
			rStrm >> nBChar; ++nRead;
			if (nBChar)
			{
				ByteString aTmp;
                nRead += SafeReadString(aTmp,nBChar,rStrm);
			    rArray.push_back(String(aTmp, eCS));
			}
			else
			    rArray.push_back(aEmptyStr);

            // #89125# Skip the extra data (for bVer67 versions this must come
            // from external knowledge)
			if (nExtraLen)
			{
				if (pExtraArray)
				{
					ByteString aTmp;
                    SafeReadString(aTmp,nExtraLen,rStrm);
					pExtraArray->push_back(String(aTmp, eCS));
                }
				else
					rStrm.SeekRel( nExtraLen );
                nRead+=nExtraLen;
			}
		}
	}
	rStrm.Seek( nOldPos );
}


WW8PLCFx_Book::~WW8PLCFx_Book()
{
	delete[] pStatus;
	delete pBook[1];
	delete pBook[0];
}

sal_uLong WW8PLCFx_Book::GetIdx() const
{
	return nIMax ? pBook[0]->GetIdx() : 0;
}

void WW8PLCFx_Book::SetIdx( sal_uLong nI )
{
	if( nIMax )
		pBook[0]->SetIdx( nI );
}

sal_uLong WW8PLCFx_Book::GetIdx2() const
{
	return nIMax ? ( pBook[1]->GetIdx() | ( ( nIsEnd ) ? 0x80000000 : 0 ) ) : 0;
}

void WW8PLCFx_Book::SetIdx2( sal_uLong nI )
{
	if( nIMax )
	{
		pBook[1]->SetIdx( nI & 0x7fffffff );
		nIsEnd = (sal_uInt16)( ( nI >> 31 ) & 1 );	// 0 oder 1
	}
}

bool WW8PLCFx_Book::SeekPos(WW8_CP nCpPos)
{
	if( !pBook[0] )
		return false;

	bool bOk = pBook[0]->SeekPosExact( nCpPos );
	bOk &= pBook[1]->SeekPosExact( nCpPos );
	nIsEnd = 0;

	return bOk;
}

WW8_CP WW8PLCFx_Book::Where()
{
	return pBook[nIsEnd]->Where();
}

long WW8PLCFx_Book::GetNoSprms( long& rStart, long& rEnd, long& rLen )
{
	void* pData;
	rEnd = LONG_MAX;
	rLen = 0;

	if (!pBook[0] || !pBook[1] || !nIMax || (pBook[nIsEnd]->GetIdx()) >= nIMax)
    {
		rStart = rEnd = LONG_MAX;
		return -1;
	}

	pBook[nIsEnd]->Get( rStart, pData );	// Pos. abfragen

	return pBook[nIsEnd]->GetIdx();
}


long WW8PLCFx_Book::GetLen() const
{
	if( nIsEnd )
    {
		ASSERT( !this, "Falscher Aufruf (1) von PLCF_Book::GetLen()" );
		return 0;
	}
	void * p;
	WW8_CP nStartPos;
	if( !pBook[0]->Get( nStartPos, p ) )
    {
		ASSERT( !this, "Falscher Aufruf (2) von PLCF_Book::GetLen()" );
		return 0;
	}
	sal_uInt16 nEndIdx = SVBT16ToShort( *((SVBT16*)p) );
	long nNum = pBook[1]->GetPos( nEndIdx );
	nNum -= nStartPos;
	return nNum;
}

void WW8PLCFx_Book::SetStatus(sal_uInt16 nIndex, eBookStatus eStat )
{
    ASSERT(nIndex < nIMax, "set status of non existing bookmark!");
    if ( nIndex < nIMax )
        pStatus[nIndex] = (eBookStatus)( pStatus[nIndex] | eStat );
}


long WW8PLCFx_Book::GetHandle() const
{
	if( !pBook[0] || !pBook[1] )
		return LONG_MAX;

	if( nIsEnd )
        return pBook[1]->GetIdx();
	else
    {
		if (const void* p = pBook[0]->GetData(pBook[0]->GetIdx()))
			return SVBT16ToShort( *((SVBT16*)p) );
		else
			return LONG_MAX;
	}
}

String WW8PLCFx_Book::GetBookmark(long nStart,long nEnd, sal_uInt16 &nIndex)
{
    bool bFound = false;
    sal_uInt16 i = 0;
    if( pBook[0] && pBook[1] )
    {
        WW8_CP nStartAkt, nEndAkt;
        do
        {
            void* p;
            sal_uInt16 nEndIdx;

            if( pBook[0]->GetData( i, nStartAkt, p ) && p )
                nEndIdx = SVBT16ToShort( *((SVBT16*)p) );
            else
            {
                ASSERT( !this, "Bookmark-EndIdx nicht lesbar" );
                nEndIdx = i;
            }

            nEndAkt = pBook[1]->GetPos( nEndIdx );

            if ((nStartAkt >= nStart) && (nEndAkt <= nEnd))
            {
                nIndex = i;
                bFound=true;
                break;
            }
            ++i;
        }
        while (i < pBook[0]->GetIMax());
    }
    return bFound ? aBookNames[i] : aEmptyStr;
}

bool WW8PLCFx_Book::MapName(String& rName)
{
	if( !pBook[0] || !pBook[1] )
		return false;

	bool bFound = false;
	sal_uInt16 i = 0;
	WW8_CP nStartAkt, nEndAkt;
	do
    {
		void* p;
		sal_uInt16 nEndIdx;

		if( pBook[0]->GetData( i, nStartAkt, p ) && p )
			nEndIdx = SVBT16ToShort( *((SVBT16*)p) );
		else
		{
			ASSERT( !this, "Bookmark-EndIdx nicht lesbar" );
			nEndIdx = i;
		}
		nEndAkt = pBook[1]->GetPos( nEndIdx );
		if (COMPARE_EQUAL == rName.CompareIgnoreCaseToAscii(aBookNames[i]))
		{
            rName = aBookNames[i];
			bFound = true;
		}
		++i;
	}
	while (!bFound && i < pBook[0]->GetIMax());
	return bFound;
}

const String* WW8PLCFx_Book::GetName() const
{
    const String *pRet = 0;
    if (!nIsEnd && (pBook[0]->GetIdx() < nIMax))
        pRet = &(aBookNames[pBook[0]->GetIdx()]);
    return pRet;
}

//-----------------------------------------
//			WW8PLCFMan
//-----------------------------------------

#ifndef DUMP

// Am Ende eines Absatzes reichen bei WW6 die Attribute bis hinter das <CR>.
// Das wird fuer die Verwendung mit dem SW um 1 Zeichen zurueckgesetzt, wenn
// dadurch kein AErger zu erwarten ist.
void WW8PLCFMan::AdjustEnds( WW8PLCFxDesc& rDesc )
{
	//Store old end position for supercool new property finder that uses
	//cp instead of fc's as nature intended
	rDesc.nOrigEndPos = rDesc.nEndPos;
    rDesc.nOrigStartPos = rDesc.nStartPos;

    /*
     Normally given ^XXX{para end}^ we don't actually insert a para end
     character into the document, so we clip the para end property one to the
     left to make the para properties end when the paragraph text does. In a
     drawing textbox we actually do insert a para end character, so we don't
     clip it. Making the para end properties end after the para end char.
    */
	if (GetDoingDrawTextBox())
        return;

	if ( (&rDesc == pPap) && rDesc.bRealLineEnd )
	{
		if ( pPap->nEndPos != LONG_MAX )	// Para adjust
		{
			nLineEnd = pPap->nEndPos;// nLineEnd zeigt *hinter* das <CR>
			pPap->nEndPos--;        // Absatzende um 1 Zeichen verkuerzen

            // gibt es bereits ein CharAttr-Ende das auf das jetzige
            // Absatzende zeigt ?  ... dann auch um 1 Zeichen verkuerzen
			if (pChp->nEndPos == nLineEnd)
				pChp->nEndPos--;

            // gibt es bereits ein Sep-Ende, das auf das jetzige Absatzende
            // zeigt ?  ... dann auch um 1 Zeichen verkuerzen
			if( pSep->nEndPos == nLineEnd )
				pSep->nEndPos--;
		}
	}
	else if ( (&rDesc == pChp) || (&rDesc == pSep) )
	{
        // Char Adjust oder Sep Adjust Wenn Ende Char-Attr == Absatzende ...
		if( (rDesc.nEndPos == nLineEnd)	&& (rDesc.nEndPos > rDesc.nStartPos) )
			rDesc.nEndPos--;			// ... dann um 1 Zeichen verkuerzen
	}
}

void WW8PLCFxDesc::ReduceByOffset()
{
	ASSERT((LONG_MAX == nStartPos) || (nStartPos <= nEndPos),
			"Attr-Anfang und -Ende ueber Kreuz" );

	if( nStartPos != LONG_MAX )
	{
		/*
		##516##,##517##
		Force the property change to happen at the beginning of this
		subdocument, same as in GetNewNoSprms, except that the target type is
		attributes attached to a piece that might span subdocument boundaries
		*/
		if (nCpOfs > nStartPos)
			nStartPos = 0;
		else
			nStartPos -= nCpOfs;
	}
	if( nEndPos   != LONG_MAX )
	{
		ASSERT(nCpOfs <= nEndPos,
			"oh oh, so much for the subdocument piece theory");
		nEndPos   -= nCpOfs;
	}
}

void WW8PLCFMan::GetNewSprms( WW8PLCFxDesc& rDesc )
{
	rDesc.pPLCFx->GetSprms(&rDesc);
	rDesc.ReduceByOffset();

	rDesc.bFirstSprm = true;
    AdjustEnds( rDesc );
    rDesc.nOrigSprmsLen = rDesc.nSprmsLen;
}

void WW8PLCFMan::GetNewNoSprms( WW8PLCFxDesc& rDesc )
{
	rDesc.nCp2OrIdx = rDesc.pPLCFx->GetNoSprms(rDesc.nStartPos, rDesc.nEndPos,
		rDesc.nSprmsLen);

	ASSERT((LONG_MAX == rDesc.nStartPos) || (rDesc.nStartPos <= rDesc.nEndPos),
			"Attr-Anfang und -Ende ueber Kreuz" );

    rDesc.ReduceByOffset();

	rDesc.bFirstSprm = true;
    rDesc.nOrigSprmsLen = rDesc.nSprmsLen;
}

sal_uInt16 WW8PLCFMan::GetId(const WW8PLCFxDesc* p) const
{
	sal_uInt16 nId;

    if (p == pFld)
        nId = eFLD;
    else if (p->nSprmsLen > 0)
        nId = maSprmParser.GetSprmId(p->pMemPos);
	else
		nId = 0;		// Id = 0 for empty attributes

	return nId;
}

WW8PLCFMan::WW8PLCFMan(WW8ScannerBase* pBase, short nType, long nStartCp,
    bool bDoingDrawTextBox)
    : maSprmParser(pBase->pWw8Fib->nVersion),
    mbDoingDrawTextBox(bDoingDrawTextBox)
{
	pWwFib = pBase->pWw8Fib;

	nLastWhereIdxCp = 0;
	memset( aD, 0, sizeof( aD ) );
	nLineEnd = LONG_MAX;
	nManType = nType;
	sal_uInt16 i;

	if( MAN_MAINTEXT == nType )
	{
		// Suchreihenfolge der Attribute
		nPLCF = MAN_ANZ_PLCF;
		pFld = &aD[0];
		pBkm = &aD[1];
		pEdn = &aD[2];
		pFtn = &aD[3];
		pAnd = &aD[4];

		pPcd = ( pBase->pPLCFx_PCD ) ? &aD[5] : 0;
		//pPcdA index == pPcd index + 1
		pPcdA = ( pBase->pPLCFx_PCDAttrs ) ? &aD[6] : 0;

		pChp = &aD[7];
		pPap = &aD[8];
		pSep = &aD[9];

		pSep->pPLCFx = pBase->pSepPLCF;
		pFtn->pPLCFx = pBase->pFtnPLCF;
		pEdn->pPLCFx = pBase->pEdnPLCF;
		pBkm->pPLCFx = pBase->pBook;
		pAnd->pPLCFx = pBase->pAndPLCF;

	}
	else
	{
		// Suchreihenfolge der Attribute
		nPLCF = 7;
		pFld = &aD[0];
		pBkm = ( pBase->pBook ) ? &aD[1] : 0;

		pPcd = ( pBase->pPLCFx_PCD ) ? &aD[2] : 0;
		//pPcdA index == pPcd index + 1
		pPcdA= ( pBase->pPLCFx_PCDAttrs ) ? &aD[3] : 0;

		pChp = &aD[4];
		pPap = &aD[5];
		pSep = &aD[6]; // Dummy

		pAnd = pFtn = pEdn = 0;		// unbenutzt bei SpezText
	}

	pChp->pPLCFx = pBase->pChpPLCF;
	pPap->pPLCFx = pBase->pPapPLCF;
	if( pPcd )
		pPcd->pPLCFx = pBase->pPLCFx_PCD;
	if( pPcdA )
		pPcdA->pPLCFx= pBase->pPLCFx_PCDAttrs;
	if( pBkm )
		pBkm->pPLCFx = pBase->pBook;

    pMagicTables = pBase->pMagicTables;

	switch( nType )					// Feld-Initialisierung
	{
        case MAN_HDFT:
            pFld->pPLCFx = pBase->pFldHdFtPLCF;
            nCpO = pWwFib->ccpText + pWwFib->ccpFtn;
            pFdoa = pBase->pHdFtFdoa;
            pTxbx = pBase->pHdFtTxbx;
            pTxbxBkd = pBase->pHdFtTxbxBkd;
            break;
        case MAN_FTN:
            pFld->pPLCFx = pBase->pFldFtnPLCF;
            nCpO = pWwFib->ccpText;
            pFdoa = pTxbx = pTxbxBkd = 0;
            break;
        case MAN_EDN:
            pFld->pPLCFx = pBase->pFldEdnPLCF;
            nCpO = pWwFib->ccpText + pWwFib->ccpFtn + pWwFib->ccpHdr +
                pWwFib->ccpAtn;
            pFdoa = pTxbx = pTxbxBkd = 0;
            break;
        case MAN_AND:
            pFld->pPLCFx = pBase->pFldAndPLCF;
            nCpO = pWwFib->ccpText + pWwFib->ccpFtn + pWwFib->ccpHdr;
            pFdoa = pTxbx = pTxbxBkd = 0;
            break;
        case MAN_TXBX:
            pFld->pPLCFx = pBase->pFldTxbxPLCF;
            nCpO = pWwFib->ccpText + pWwFib->ccpFtn + pWwFib->ccpHdr +
                pWwFib->ccpMcr + pWwFib->ccpAtn + pWwFib->ccpEdn;
            pTxbx = pBase->pMainTxbx;
            pTxbxBkd = pBase->pMainTxbxBkd;
            pFdoa = 0;
            break;
        case MAN_TXBX_HDFT:
            pFld->pPLCFx = pBase->pFldTxbxHdFtPLCF;
            nCpO = pWwFib->ccpText + pWwFib->ccpFtn + pWwFib->ccpHdr +
                pWwFib->ccpMcr + pWwFib->ccpAtn + pWwFib->ccpEdn +
                pWwFib->ccpTxbx;
            pTxbx = pBase->pHdFtTxbx;
            pTxbxBkd = pBase->pHdFtTxbxBkd;
            pFdoa = 0;
            break;
        default:
            pFld->pPLCFx = pBase->pFldPLCF;
            nCpO = 0;
            pFdoa = pBase->pMainFdoa;
            pTxbx = pBase->pMainTxbx;
            pTxbxBkd = pBase->pMainTxbxBkd;
            break;
	}

	if( nStartCp || nCpO )
		SeekPos( nStartCp );	// PLCFe auf Text-StartPos einstellen

	// initialisieren der Member-Vars Low-Level
	GetChpPLCF()->ResetAttrStartEnd();
	GetPapPLCF()->ResetAttrStartEnd();
	for( i=0; i < nPLCF; i++)
	{
		WW8PLCFxDesc* p = &aD[i];

		/*
		##516##,##517##
		For subdocuments we modify the cp of properties to be relative to
		the beginning of subdocuments, we should also do the same for
		piecetable changes, and piecetable properties, otherwise a piece
		change that happens in a subdocument is lost.
		*/
		p->nCpOfs = ( p == pChp || p == pPap || p == pBkm || p == pPcd ||
			p == pPcdA ) ? nCpO : 0;

		p->nCp2OrIdx = 0;
		p->bFirstSprm = false;
		p->pIdStk = 0;

		if ((p == pChp) || (p == pPap))
			p->nStartPos = p->nEndPos = nStartCp;
		else
			p->nStartPos = p->nEndPos = LONG_MAX;
	}

	// initialisieren der Member-Vars High-Level
	for( i=0; i<nPLCF; i++){
		WW8PLCFxDesc* p = &aD[i];

		if( !p->pPLCFx )
		{
			p->nStartPos = p->nEndPos = LONG_MAX;
			continue;
		}

		if( p->pPLCFx->IsSprm() )
		{
			// Vorsicht: nEndPos muss bereits
			p->pIdStk = new std::stack<sal_uInt16>;
			if ((p == pChp) || (p == pPap))
			{
				WW8_CP nTemp = p->nEndPos+p->nCpOfs;
				p->pMemPos = 0;
                p->nSprmsLen = 0;
				p->nStartPos = nTemp;
				if (!(*p->pPLCFx).SeekPos(p->nStartPos))
					p->nEndPos = p->nStartPos = LONG_MAX;
				else
					GetNewSprms( *p );
			}
			else
				GetNewSprms( *p );	    // bei allen PLCFen initialisiert sein
		}
		else if( p->pPLCFx )
            GetNewNoSprms( *p );
	}
}

WW8PLCFMan::~WW8PLCFMan()
{
	for( sal_uInt16 i=0; i<nPLCF; i++)
		delete aD[i].pIdStk;
}

// 0. welche Attr.-Klasse,
// 1. ob ein Attr.-Start ist,
// 2. CP, wo ist naechste Attr.-Aenderung
sal_uInt16 WW8PLCFMan::WhereIdx(bool* pbStart, long* pPos) const
{
    ASSERT(nPLCF,"What the hell");
	long nNext = LONG_MAX;	// SuchReihenfolge:
	sal_uInt16 nNextIdx = nPLCF;// first ending found ( CHP, PAP, ( SEP ) ),
	bool bStart = true;		// dann Anfaenge finden ( ( SEP ), PAP, CHP )
	sal_uInt16 i;
	const WW8PLCFxDesc* pD;
	for (i=0; i < nPLCF; i++)
	{
		pD = &aD[i];
		if (pD != pPcdA)
		{
			if(	(pD->nEndPos < nNext) && (pD->nStartPos == LONG_MAX) )
			{
                // sonst ist Anfang = Ende
				nNext = pD->nEndPos;
				nNextIdx = i;
				bStart = false;
			}
		}
	}
	for (i=nPLCF; i > 0; i--)
	{
		pD = &aD[i-1];
		if (pD != pPcdA)
		{
			if( pD->nStartPos < nNext )
			{
				nNext = pD->nStartPos;
				nNextIdx = i-1;
				bStart = true;
			}
		}
	}
	if( pPos )
		*pPos = nNext;
	if( pbStart )
		*pbStart = bStart;
	return nNextIdx;
}


void WW8PLCFMan::SeekPos( long nNewCp )
{
	pChp->pPLCFx->SeekPos( nNewCp + nCpO ); // Attribute neu
	pPap->pPLCFx->SeekPos( nNewCp + nCpO ); // aufsetzen
	pFld->pPLCFx->SeekPos( nNewCp );
	if( pPcd )
		pPcd->pPLCFx->SeekPos( nNewCp + nCpO );
	if( pBkm )
		pBkm->pPLCFx->SeekPos( nNewCp + nCpO );
}

void WW8PLCFMan::SaveAllPLCFx( WW8PLCFxSaveAll& rSave ) const
{
	sal_uInt16 i, n=0;
	if( pPcd )
		pPcd->Save(  rSave.aS[n++] );
	if( pPcdA )
		pPcdA->Save( rSave.aS[n++] );

	for(i=0; i<nPLCF; ++i)
		if( pPcd != &aD[i] && pPcdA != &aD[i] )
			aD[i].Save( rSave.aS[n++] );
}

void WW8PLCFMan::RestoreAllPLCFx( const WW8PLCFxSaveAll& rSave )
{
	sal_uInt16 i, n=0;
	if( pPcd )
		pPcd->Restore(  rSave.aS[n++] );
	if( pPcdA )
		pPcdA->Restore( rSave.aS[n++] );

	for(i=0; i<nPLCF; ++i)
		if( pPcd != &aD[i] && pPcdA != &aD[i] )
			aD[i].Restore( rSave.aS[n++] );
}

void WW8PLCFMan::GetSprmStart( short nIdx, WW8PLCFManResult* pRes ) const
{
	memset( pRes, 0, sizeof( WW8PLCFManResult ) );

	// Pruefen !!!

	pRes->nMemLen = 0;

	const WW8PLCFxDesc* p = &aD[nIdx];

    // first Sprm in a Group
    if( p->bFirstSprm )
    {
        if( p == pPap )
            pRes->nFlags |= MAN_MASK_NEW_PAP;
        else if( p == pSep )
            pRes->nFlags |= MAN_MASK_NEW_SEP;
    }
    pRes->pMemPos = p->pMemPos;
    pRes->nSprmId = GetId(p);
	pRes->nCp2OrIdx = p->nCp2OrIdx;
    if (p->nSprmsLen)
    {
        // Length of actual sprm
        pRes->nMemLen = maSprmParser.GetSprmSize(pRes->nSprmId, pRes->pMemPos);
    }
}

void WW8PLCFMan::GetSprmEnd( short nIdx, WW8PLCFManResult* pRes ) const
{
	memset( pRes, 0, sizeof( WW8PLCFManResult ) );

	const WW8PLCFxDesc* p = &aD[nIdx];

    if (!(p->pIdStk->empty()))
        pRes->nSprmId = p->pIdStk->top();		// get end position
    else
    {
        ASSERT( !this, "No Id on the Stack" );
        pRes->nSprmId = 0;
    }
}

void WW8PLCFMan::GetNoSprmStart( short nIdx, WW8PLCFManResult* pRes ) const
{
	const WW8PLCFxDesc* p = &aD[nIdx];

	pRes->nCpPos = p->nStartPos;
	pRes->nMemLen = p->nSprmsLen;
	pRes->nCp2OrIdx = p->nCp2OrIdx;

	if( p == pFld )
		pRes->nSprmId = eFLD;
	else if( p == pFtn )
		pRes->nSprmId = eFTN;
	else if( p == pEdn )
		pRes->nSprmId = eEDN;
	else if( p == pBkm )
		pRes->nSprmId = eBKN;
	else if( p == pAnd )
		pRes->nSprmId = eAND;
	else if( p == pPcd )
	{
		//We slave the piece table attributes to the piece table, the piece
		//table attribute iterator contains the sprms for this piece.
		GetSprmStart( nIdx+1, pRes );
	}
	else
		pRes->nSprmId = 0;			// default: not found
}

void WW8PLCFMan::GetNoSprmEnd( short nIdx, WW8PLCFManResult* pRes ) const
{
	pRes->nMemLen = -1;		// Ende-Kennzeichen

	if( &aD[nIdx] == pBkm )
		pRes->nSprmId = eBKN;
	else if( &aD[nIdx] == pPcd )
	{
		//We slave the piece table attributes to the piece table, the piece
		//table attribute iterator contains the sprms for this piece.
		GetSprmEnd( nIdx+1, pRes );
	}
	else
		pRes->nSprmId = 0;
}

bool WW8PLCFMan::TransferOpenSprms(std::stack<sal_uInt16> &rStack)
{
    for (int i = 0; i < nPLCF; ++i)
    {
        WW8PLCFxDesc* p = &aD[i];
        if (!p || !p->pIdStk)
            continue;
        while (!p->pIdStk->empty())
        {
            rStack.push(p->pIdStk->top());
            p->pIdStk->pop();
        }
    }
    return rStack.empty();
}

void WW8PLCFMan::AdvSprm(short nIdx, bool bStart)
{
	WW8PLCFxDesc* p = &aD[nIdx];	// Sprm-Klasse(!) ermitteln

	p->bFirstSprm = false;
	if( bStart )
	{
		sal_uInt16 nLastId = GetId(p);
		p->pIdStk->push(nLastId);   // merke Id fuer Attribut-Ende

		if( p->nSprmsLen )
		{	/*
				Pruefe, ob noch Sprm(s) abzuarbeiten sind
			*/
			if( p->pMemPos )
			{
				// Length of last sprm
				sal_uInt16 nSprmL = maSprmParser.GetSprmSize(nLastId, p->pMemPos);

				// Gesamtlaenge Sprms um SprmLaenge verringern
				p->nSprmsLen -= nSprmL;

				else
					p->pMemPos += nSprmL;
			}
			else
				p->nSprmsLen = 0;
		}
		if (p->nSprmsLen < maSprmParser.MinSprmLen())
			p->nStartPos = LONG_MAX;	// es folgen Enden
	}
	else
	{
		if (!(p->pIdStk->empty()))
			p->pIdStk->pop();
		if (p->pIdStk->empty())
		{
			if ( (p == pChp) || (p == pPap) )
			{
				p->pMemPos = 0;
                p->nSprmsLen = 0;
				p->nStartPos = p->nOrigEndPos+p->nCpOfs;

                /*
                #93702#
                On failed seek we have run out of sprms, probably.  But if its
                a fastsaved file (has pPcd) then we may be just in a sprm free
                gap between pieces that have them, so set dirty flag in sprm
                finder to consider than.
                */
			    if (!(*p->pPLCFx).SeekPos(p->nStartPos))
                {
                    p->nEndPos = LONG_MAX;
                    p->pPLCFx->SetDirty(true);
                }
                if (!p->pPLCFx->GetDirty() || pPcd)
                    GetNewSprms( *p );
                p->pPLCFx->SetDirty(false);

                /*
                #i2325#

			}
			else
			{
				(*p->pPLCFx)++;		// next Group of Sprms
				p->pMemPos = 0;		// !!!
                p->nSprmsLen = 0;
				GetNewSprms( *p );
			}
			ASSERT( p->nStartPos <= p->nEndPos, "Attribut ueber Kreuz" );
		}
	}
}

void WW8PLCFMan::AdvNoSprm(short nIdx, bool bStart)
{
	/*
	For the case of a piece table we slave the piece table attribute iterator
	to the piece table and access it through that only. They are two separate
	structures, but act together as one logical one. The attributes only go
	to the next entry when the piece changes
	*/
	WW8PLCFxDesc* p = &aD[nIdx];

	if( p == pPcd )
	{
		AdvSprm(nIdx+1,bStart);
		if( bStart )
			p->nStartPos = aD[nIdx+1].nStartPos;
		else
		{
			if (aD[nIdx+1].pIdStk->empty())
			{
                WW8PLCFx_PCD *pTemp = (WW8PLCFx_PCD*)(pPcd->pPLCFx);
                /*
                #i2325#
                As per normal, go on to the next set of properties, i.e. we
                have traversed over to the next piece.  With a clipstart set
                we are being told to reread the current piece sprms so as to
                reapply them to a new chp or pap range.
                */
                if (pTemp->GetClipStart() == -1)
				    (*p->pPLCFx)++;
				p->pMemPos = 0;
                p->nSprmsLen = 0;
				GetNewSprms( aD[nIdx+1] );
				GetNewNoSprms( *p );
                if (pTemp->GetClipStart() != -1)
                {
                    /*
                    #i2325#, now we will force our starting position to the
                    clipping start so as to force the application of these
                    sprms after the current pap/chp sprms so as to apply the
                    fastsave sprms to the current range.
                    */
                    p->nStartPos = pTemp->GetClipStart();
                    pTemp->SetClipStart(-1);
                }
			}
		}
	}
	else
	{                                  // NoSprm ohne Ende
		(*p->pPLCFx)++;
		p->pMemPos = 0;						// MemPos ungueltig
        p->nSprmsLen = 0;
		GetNewNoSprms( *p );
	}
}


// Rueckgabe true fuer Anfang eines Attributes oder Fehler,
//			 false fuer Ende d. Attr
// Restliche Rueckgabewerte werden in der vom Aufrufer zu stellenden Struktur
// WW8PclxManResults geliefert.
bool WW8PLCFMan::Get(WW8PLCFManResult* pRes) const
{
	memset( pRes, 0, sizeof( WW8PLCFManResult ) );
	bool bStart;
	sal_uInt16 nIdx = WhereIdx(&bStart);

	if( nIdx >= nPLCF )
    {
		ASSERT( !this, "Position not found" );
		return true;
	}

	if( aD[nIdx].pPLCFx->IsSprm() )
	{
		if( bStart )
		{
			GetSprmStart( nIdx, pRes );
			return true;
		}
		else
		{
			GetSprmEnd( nIdx, pRes );
			return false;
		}
	}
    else
    {
		if( bStart )
        {
			GetNoSprmStart( nIdx, pRes );
			return true;
		}
        else
        {
			GetNoSprmEnd( nIdx, pRes );
			return false;
		}
	}
}

sal_uInt16 WW8PLCFMan::GetColl() const
{
	if( pPap->pPLCFx )
		return  pPap->pPLCFx->GetIstd();
	else
    {
		ASSERT( !this, "GetColl ohne PLCF_Pap" );
		return 0;
	}
}


const sal_uInt8* WW8PLCFMan::HasParaSprm( sal_uInt16 nId ) const
{
	return ((WW8PLCFx_Cp_FKP*)pPap->pPLCFx)->HasSprm( nId );
}

const sal_uInt8* WW8PLCFMan::HasCharSprm( sal_uInt16 nId ) const
{
	return ((WW8PLCFx_Cp_FKP*)pChp->pPLCFx)->HasSprm( nId );
}

bool WW8PLCFMan::HasCharSprm(sal_uInt16 nId,
    std::vector<const sal_uInt8 *> &rResult) const
{
    return ((WW8PLCFx_Cp_FKP*)pChp->pPLCFx)->HasSprm(nId, rResult);
}

#endif // !DUMP

void WW8PLCFx::Save( WW8PLCFxSave1& rSave ) const
{
 	rSave.nPLCFxPos    = GetIdx();
	rSave.nPLCFxPos2   = GetIdx2();
	rSave.nPLCFxMemOfs = 0;
	rSave.nStartFC     = GetStartFc();
}

void WW8PLCFx::Restore( const WW8PLCFxSave1& rSave )
{
	SetIdx(     rSave.nPLCFxPos  );
	SetIdx2(    rSave.nPLCFxPos2 );
	SetStartFc( rSave.nStartFC   );
}

sal_uLong WW8PLCFx_Cp_FKP::GetIdx2() const
{
	return GetPCDIdx();
}

void WW8PLCFx_Cp_FKP::SetIdx2( sal_uLong nIdx )
{
	SetPCDIdx( nIdx );
}

void WW8PLCFx_Cp_FKP::Save( WW8PLCFxSave1& rSave ) const
{
	WW8PLCFx::Save( rSave );

	rSave.nAttrStart = nAttrStart;
	rSave.nAttrEnd   = nAttrEnd;
	rSave.bLineEnd   = bLineEnd;
}

void WW8PLCFx_Cp_FKP::Restore( const WW8PLCFxSave1& rSave )
{
	WW8PLCFx::Restore( rSave );

	nAttrStart = rSave.nAttrStart;
	nAttrEnd   = rSave.nAttrEnd;
	bLineEnd   = rSave.bLineEnd;
}

void WW8PLCFxDesc::Save( WW8PLCFxSave1& rSave ) const
{
	if( pPLCFx )
	{
		pPLCFx->Save( rSave );
		if( pPLCFx->IsSprm() )
		{
			WW8PLCFxDesc aD;
			aD.nStartPos = nOrigStartPos+nCpOfs;
            aD.nCpOfs = rSave.nCpOfs = nCpOfs;
            if (!(pPLCFx->SeekPos(aD.nStartPos)))
            {
                aD.nEndPos = LONG_MAX;
                pPLCFx->SetDirty(true);
            }
            pPLCFx->GetSprms(&aD);
            pPLCFx->SetDirty(false);
            aD.ReduceByOffset();
            rSave.nStartCp = aD.nStartPos;
			rSave.nPLCFxMemOfs = nOrigSprmsLen - nSprmsLen;
		}
	}
}

void WW8PLCFxDesc::Restore( const WW8PLCFxSave1& rSave )
{
	if( pPLCFx )
	{
		pPLCFx->Restore( rSave );
		if( pPLCFx->IsSprm() )
		{
			WW8PLCFxDesc aD;
			aD.nStartPos = rSave.nStartCp+rSave.nCpOfs;
            nCpOfs = aD.nCpOfs = rSave.nCpOfs;
            if (!(pPLCFx->SeekPos(aD.nStartPos)))
            {
                aD.nEndPos = LONG_MAX;
                pPLCFx->SetDirty(true);
            }
            pPLCFx->GetSprms(&aD);
            pPLCFx->SetDirty(false);
            aD.ReduceByOffset();
			pMemPos = aD.pMemPos + rSave.nPLCFxMemOfs;
		}
	}
}

//-----------------------------------------


WW8Fib::WW8Fib( SvStream& rSt, sal_uInt8 nWantedVersion,sal_uInt32 nOffset )
    : nFibError( 0 )
{
	sal_uInt8 aBits1;
	sal_uInt8 aBits2;
	sal_uInt8 aVer8Bits1;	// nur ab WinWord 8 benutzt
	rSt.Seek( nOffset );
	/*
		Wunsch-Nr vermerken, File-Versionsnummer ermitteln
		und gegen Wunsch-Nr. checken !
	*/
	nVersion = nWantedVersion;
	rSt >> wIdent;
	rSt >> nFib;
	rSt >> nProduct;
	if( 0 != rSt.GetError() )
	{
		sal_Int16 nFibMin;
		sal_Int16 nFibMax;
		// note: 6 stands for "6 OR 7",  7 stands for "ONLY 7"
		switch( nVersion )
        {
            case 6:
                nFibMin = 0x0065;	// von 101 WinWord 6.0
                                    //     102    "
                                    // und 103 WinWord 6.0 fuer Macintosh
                                    //     104    "
                nFibMax = 0x0069;	// bis 105 WinWord 95
                break;
            case 7:
                nFibMin = 0x0069;	// von 105 WinWord 95
                nFibMax = 0x0069;	// bis 105 WinWord 95
                break;
            case 8:
                nFibMin = 0x006A;	// von 106 WinWord 97
                nFibMax = 0x00c1;	// bis 193 WinWord 97 (?)
                break;
			nFibError = ERR_SWG_READ_ERROR;	// Error melden
			return;                         // und hopp raus!
		}
	}

	// praktische Hilfsvariablen:
	bool bVer67 = ((6 == nVersion) || (7 == nVersion));
	bool bVer8  =  (8 == nVersion);

	// Hilfs-Varis fuer Ver67:
	sal_Int16 pnChpFirst_Ver67=0;
	sal_Int16 pnPapFirst_Ver67=0;
	sal_Int16 cpnBteChp_Ver67=0;
	sal_Int16 cpnBtePap_Ver67=0;

	// und auf gehts: FIB einlesen
	rSt >> lid;
	rSt >> pnNext;
	rSt >> aBits1;
	rSt >> aBits2;
	rSt >> nFibBack;
	rSt >> lKey1;
	rSt >> lKey2;
	rSt >> envr;
	rSt >> aVer8Bits1;		// unter Ver67  nur leeres Reservefeld
                            // Inhalt von aVer8Bits1
            				//
            				// sal_uInt8 fMac              :1;
            				// sal_uInt8 fEmptySpecial     :1;
            				// sal_uInt8 fLoadOverridePage :1;
            				// sal_uInt8 fFuturesavedUndo  :1;
            				// sal_uInt8 fWord97Saved      :1;
            				// sal_uInt8 :3;
	rSt >> chse;
	rSt >> chseTables;
	rSt >> fcMin;
	rSt >> fcMac;


// Ende des Einschubs fuer WW8 *******************************************

		// Marke: "rglw"  Beginning of the array of longs
	rSt >> cbMac;

		// 2 Longs uebergehen, da unwichtiger Quatsch
	rSt.SeekRel( 2 * sizeof( sal_Int32) );

		// weitere 2 Longs nur bei Ver67 ueberspringen
	if( bVer67 )
		rSt.SeekRel( 2 * sizeof( sal_Int32) );

	rSt >> ccpText;
	rSt >> ccpFtn;
	rSt >> ccpHdr;
	rSt >> ccpMcr;
	rSt >> ccpAtn;
	rSt >> ccpEdn;
	rSt >> ccpTxbx;
	rSt >> ccpHdrTxbx;

		// weiteres Long nur bei Ver67 ueberspringen
	if( bVer67 )
		rSt.SeekRel( 1 * sizeof( sal_Int32) );
	else
	{
// Einschub fuer WW8 *****************************************************
		rSt >> pnFbpChpFirst;
		rSt >> pnChpFirst;
		rSt >> cpnBteChp;
		rSt >> pnFbpPapFirst;
		rSt >> pnPapFirst;
		rSt >> cpnBtePap;
		rSt >> pnFbpLvcFirst;
		rSt >> pnLvcFirst;
		rSt >> cpnBteLvc;
		rSt >> fcIslandFirst;
		rSt >> fcIslandLim;
		rSt >> cfclcb;
	}

// Ende des Einschubs fuer WW8 *******************************************

		// Marke: "rgfclcb" Beginning of array of FC/LCB pairs.
	rSt >> fcStshfOrig;
	rSt >> lcbStshfOrig;
	rSt >> fcStshf;
	rSt >> lcbStshf;
	rSt >> fcPlcffndRef;
	rSt >> lcbPlcffndRef;
	rSt >> fcPlcffndTxt;
	rSt >> lcbPlcffndTxt;
	rSt >> fcPlcfandRef;
	rSt >> lcbPlcfandRef;
	rSt >> fcPlcfandTxt;
	rSt >> lcbPlcfandTxt;
	rSt >> fcPlcfsed;
	rSt >> lcbPlcfsed;
	rSt >> fcPlcfpad;
	rSt >> lcbPlcfpad;
	rSt >> fcPlcfphe;
	rSt >> lcbPlcfphe;
	rSt >> fcSttbfglsy;
	rSt >> lcbSttbfglsy;
	rSt >> fcPlcfglsy;
	rSt >> lcbPlcfglsy;
	rSt >> fcPlcfhdd;
	rSt >> lcbPlcfhdd;
	rSt >> fcPlcfbteChpx;

	rSt >> fcPlcfdoaMom;
	rSt >> lcbPlcfdoaMom;
	rSt >> fcPlcfdoaHdr;
	rSt >> lcbPlcfdoaHdr;
	rSt >> fcPlcfspaMom;
	rSt >> lcbPlcfspaMom;
	rSt >> fcPlcfspaHdr;
	rSt >> lcbPlcfspaHdr;

	rSt >> fcPlcfAtnbkf;
	rSt >> lcbPlcfAtnbkf;
	rSt >> fcPlcfAtnbkl;
	rSt >> lcbPlcfAtnbkl;
	rSt >> fcPms;
	rSt >> lcbPMS;
	rSt >> fcFormFldSttbf;
	rSt >> lcbFormFldSttbf;
	rSt >> fcPlcfendRef;
	rSt >> lcbPlcfendRef;
	rSt >> fcPlcfendTxt;
	rSt >> lcbPlcfendTxt;
	rSt >> fcPlcffldEdn;
	rSt >> lcbPlcffldEdn;
	rSt >> fcPlcfpgdEdn;
	rSt >> lcbPlcfpgdEdn;
	rSt >> fcDggInfo;
	rSt >> lcbDggInfo;
	rSt >> fcSttbfRMark;
	rSt >> lcbSttbfRMark;
	rSt >> fcSttbfCaption;
	rSt >> lcbSttbfCaption;
	rSt >> fcSttbAutoCaption;
	rSt >> lcbSttbAutoCaption;
	rSt >> fcPlcfwkb;
	rSt >> lcbPlcfwkb;
	rSt >> fcPlcfspl;
	rSt >> lcbPlcfspl;
	rSt >> fcPlcftxbxTxt;
	rSt >> lcbPlcftxbxTxt;
	rSt >> fcPlcffldTxbx;
	rSt >> lcbPlcffldTxbx;
	rSt >> fcPlcfHdrtxbxTxt;
	rSt >> lcbPlcfHdrtxbxTxt;
	rSt >> fcPlcffldHdrTxbx;
	rSt >> lcbPlcffldHdrTxbx;

	if( 0 == rSt.GetError() )
	{
		// Bit-Flags setzen
		fDot        =   aBits1 & 0x01       ;
		fGlsy       = ( aBits1 & 0x02 ) >> 1;
		fComplex    = ( aBits1 & 0x04 ) >> 2;
		fHasPic     = ( aBits1 & 0x08 ) >> 3;
		cQuickSaves = ( aBits1 & 0xf0 ) >> 4;
		fEncrypted  =   aBits2 & 0x01       ;
		fWhichTblStm= ( aBits2 & 0x02 ) >> 1;
		// dummy    = ( aBits2 & 0x0e ) >> 1;
		fExtChar    = ( aBits2 & 0x10 ) >> 4;
		// dummy    = ( aBits2 & 0xe0 ) >> 5;

		/*
			ggfs. Ziel-Varaiblen, aus xxx_Ver67 fuellen
			oder Flags setzen
		*/
		if (bVer67)
		{
			pnChpFirst = pnChpFirst_Ver67;
			pnPapFirst = pnPapFirst_Ver67;
			cpnBteChp = cpnBteChp_Ver67;
			cpnBtePap = cpnBtePap_Ver67;
		}
		else if( bVer8 )
		{
		  fMac              =   aVer8Bits1	& 0x01			 ;
		  fEmptySpecial     = ( aVer8Bits1  & 0x02 ) >> 1;
		  fLoadOverridePage = ( aVer8Bits1  & 0x04 ) >> 2;
		  fFuturesavedUndo  = ( aVer8Bits1  & 0x08 ) >> 3;
		  fWord97Saved      = ( aVer8Bits1  & 0x10 ) >> 4;
		  fWord2000Saved    = ( aVer8Bits1  & 0x20 ) >> 5;

			/*
				speziell fuer WW8:
				ermittle die Werte fuer PLCF LST und PLF LFO
				und PLCF fuer TextBox-Break-Deskriptoren
			*/
			long nOldPos = rSt.Tell();
			rSt.Seek( 0x02e2 );
			rSt >> fcPlcfLst;
			rSt >> lcbPlcfLst;
			rSt >> fcPlfLfo;
			rSt >> lcbPlfLfo;
			rSt >> fcPlcftxbxBkd;
			rSt >> lcbPlcftxbxBkd;
			rSt >> fcPlcfHdrtxbxBkd;
			rSt >> lcbPlcfHdrtxbxBkd;
			if( 0 != rSt.GetError() )
			{
				nFibError = ERR_SWG_READ_ERROR;
			}

			rSt.Seek( 0x372 );			// fcSttbListNames
			rSt >> fcSttbListNames;
			rSt >> lcbSttbListNames;
            rSt.Seek( 0x382 );			// MagicTables
            rSt >> fcMagicTable;
			rSt >> lcbMagicTable;
			if( 0 != rSt.GetError() )
				nFibError = ERR_SWG_READ_ERROR;

			rSt.Seek( nOldPos );
		}
	}
	else
	{
		nFibError = ERR_SWG_READ_ERROR;		// Error melden
	}
}


WW8Fib::WW8Fib(sal_uInt8 nVer)
{
	memset(this, 0, sizeof(*this));
	nVersion = nVer;
	if (8 == nVer)
	{
		fcMin = 0x400;
		wIdent = 0xa5ec;
		nFib = 0xc2;
		nFibBack = 0xbf;
		nProduct = 0x204D;

		csw = 0x0e;		// muss das sein ???
        cfclcb = 0x6c;	//      -""-
		clw = 0x16;		// 		-""-
		pnFbpChpFirst = pnFbpPapFirst = pnFbpLvcFirst = 0x000fffff;
		fExtChar = true;
        fWord97Saved = fWord2000Saved = true;

        // diese Flags muessen nicht gesetzt werden; koennen aber.
        //	wMagicCreated = wMagicRevised = 0x6a62;
        //	wMagicCreatedPrivate = wMagicRevisedPrivate = 0xb3b2;
        //

		wMagicCreated = 0x6143;
		wMagicRevised = 0x6C6F;
		wMagicCreatedPrivate = 0x6E61;
		wMagicRevisedPrivate = 0x3136;
	}
	else
	{
		fcMin = 0x300;
		wIdent = 0xa5dc;
		nFib = nFibBack = 0x65;
		nProduct = 0xc02d;
	}

	lid = lidFE = 0x407;
}

bool WW8Fib::Write(SvStream& rStrm)
{
    sal_uInt8 *pDataPtr = new sal_uInt8[ fcMin ];
    sal_uInt8 *pData = pDataPtr;
	memset( pData, 0, fcMin );

	bool bVer8 = 8 == nVersion;

	sal_uLong nPos = rStrm.Tell();
	cbMac = rStrm.Seek( STREAM_SEEK_TO_END );
	rStrm.Seek( nPos );

	Set_UInt16( pData, wIdent );
	Set_UInt16( pData, nFib );
	Set_UInt16( pData, nProduct );
	Set_UInt16( pData, lid );
	Set_UInt16( pData, pnNext );

	sal_uInt16 nBits16 = 0;
	if( fDot ) 			nBits16 |= 0x0001;
	if( fGlsy) 			nBits16 |= 0x0002;
	if( fComplex )		nBits16 |= 0x0004;
	if( fHasPic ) 		nBits16 |= 0x0008;
	nBits16 |= (0xf0 & ( cQuickSaves << 4 ));
	if( fEncrypted ) 	nBits16 |= 0x0100;
	if( fWhichTblStm ) 	nBits16 |= 0x0200;
	if( fExtChar ) 		nBits16 |= 0x1000;
	Set_UInt16( pData, nBits16 );

	Set_UInt16( pData, nFibBack );
	Set_UInt16( pData, lKey1 );
	Set_UInt16( pData, lKey2 );
	Set_UInt8( pData, envr );

	sal_uInt8 nBits8 = 0;
	if( bVer8 )
	{
		if( fMac ) 					nBits8 |= 0x0001;
		if( fEmptySpecial ) 		nBits8 |= 0x0002;
		if( fLoadOverridePage )		nBits8 |= 0x0004;
		if( fFuturesavedUndo ) 		nBits8 |= 0x0008;
		if( fWord97Saved ) 			nBits8 |= 0x0010;
        if( fWord2000Saved )        nBits8 |= 0x0020;
	}
	// unter Ver67 these are only reserved
	Set_UInt8( pData, nBits8  );

	Set_UInt16( pData, chse );
	Set_UInt16( pData, chseTables );
	Set_UInt32( pData, fcMin );
	Set_UInt32( pData, fcMac );

// Einschub fuer WW8 *****************************************************

	// Marke: "rgsw"  Beginning of the array of shorts
	if( bVer8 )
	{
		Set_UInt16( pData, csw );
		Set_UInt16( pData, wMagicCreated );
		Set_UInt16( pData, wMagicRevised );
		Set_UInt16( pData, wMagicCreatedPrivate );
		Set_UInt16( pData, wMagicRevisedPrivate );
		pData += 9 * sizeof( sal_Int16 );
		Set_UInt16( pData, lidFE );
		Set_UInt16( pData, clw );
	}

// Ende des Einschubs fuer WW8 *******************************************

	// Marke: "rglw"  Beginning of the array of longs
	Set_UInt32( pData, cbMac );

	// 2 Longs uebergehen, da unwichtiger Quatsch
	pData += 2 * sizeof( sal_Int32);

	// weitere 2 Longs nur bei Ver67 ueberspringen
	if( !bVer8 )
        pData += 2 * sizeof( sal_Int32);

	Set_UInt32( pData, ccpText );
	Set_UInt32( pData, ccpFtn );
	Set_UInt32( pData, ccpHdr );
	Set_UInt32( pData, ccpMcr );
	Set_UInt32( pData, ccpAtn );
	Set_UInt32( pData, ccpEdn );
	Set_UInt32( pData, ccpTxbx );
	Set_UInt32( pData, ccpHdrTxbx );

		// weiteres Long nur bei Ver67 ueberspringen
	if( !bVer8 )
        pData += 1 * sizeof( sal_Int32);
// Ende des Einschubs fuer WW8 *******************************************

	// Marke: "rgfclcb" Beginning of array of FC/LCB pairs.
	Set_UInt32( pData, fcStshfOrig );
	Set_UInt32( pData, lcbStshfOrig );
	Set_UInt32( pData, fcStshf );
	Set_UInt32( pData, lcbStshf );
	Set_UInt32( pData, fcPlcffndRef );
	Set_UInt32( pData, lcbPlcffndRef );
	Set_UInt32( pData, fcPlcffndTxt );
	Set_UInt32( pData, lcbPlcffndTxt );
	Set_UInt32( pData, fcPlcfandRef );
	Set_UInt32( pData, lcbPlcfandRef );
	Set_UInt32( pData, fcPlcfandTxt );
	Set_UInt32( pData, lcbPlcfandTxt );
	Set_UInt32( pData, fcPlcfsed );
	Set_UInt32( pData, lcbPlcfsed );
	Set_UInt32( pData, fcPlcfpad );
	Set_UInt32( pData, lcbPlcfpad );
	Set_UInt32( pData, fcPlcfphe );
	Set_UInt32( pData, lcbPlcfphe );
	Set_UInt32( pData, fcSttbfglsy );
	Set_UInt32( pData, lcbSttbfglsy );
	Set_UInt32( pData, fcPlcfglsy );
	Set_UInt32( pData, lcbPlcfglsy );
	Set_UInt32( pData, fcPlcfhdd );
	Set_UInt32( pData, lcbPlcfhdd );
	Set_UInt32( pData, fcPlcfbteChpx );
	Set_UInt32( pData, lcbPlcfbteChpx );
	Set_UInt32( pData, fcPlcfbtePapx );
	Set_UInt32( pData, lcbPlcfbtePapx );
	Set_UInt32( pData, fcPlcfsea );
	Set_UInt32( pData, lcbPlcfsea );
	Set_UInt32( pData, fcSttbfffn );
	Set_UInt32( pData, lcbSttbfffn );
	Set_UInt32( pData, fcPlcffldMom );
	Set_UInt32( pData, lcbPlcffldMom );
	Set_UInt32( pData, fcPlcffldHdr );
	Set_UInt32( pData, lcbPlcffldHdr );
	Set_UInt32( pData, fcPlcffldFtn );
	Set_UInt32( pData, lcbPlcffldFtn );
	Set_UInt32( pData, fcPlcffldAtn );
	Set_UInt32( pData, lcbPlcffldAtn );
	Set_UInt32( pData, fcPlcffldMcr );
	Set_UInt32( pData, lcbPlcffldMcr );
	Set_UInt32( pData, fcSttbfbkmk );
	Set_UInt32( pData, lcbSttbfbkmk );
	Set_UInt32( pData, fcPlcfbkf );
	Set_UInt32( pData, lcbPlcfbkf );
	Set_UInt32( pData, fcPlcfbkl );
	Set_UInt32( pData, lcbPlcfbkl );
	Set_UInt32( pData, fcCmds );
	Set_UInt32( pData, lcbCmds );
	Set_UInt32( pData, fcPlcfmcr );
	Set_UInt32( pData, lcbPlcfmcr );
	Set_UInt32( pData, fcSttbfmcr );

	Set_UInt32( pData, fcPlcfdoaMom ); // nur bei Ver67, in Ver8 unused
	Set_UInt32( pData, lcbPlcfdoaMom ); // nur bei Ver67, in Ver8 unused
	Set_UInt32( pData, fcPlcfdoaHdr ); // nur bei Ver67, in Ver8 unused
	Set_UInt32( pData, lcbPlcfdoaHdr ); // nur bei Ver67, in Ver8 unused

	Set_UInt32( pData, fcPlcfspaMom ); // in Ver67 leere Reserve
	Set_UInt32( pData, lcbPlcfspaMom ); // in Ver67 leere Reserve
	Set_UInt32( pData, fcPlcfspaHdr ); // in Ver67 leere Reserve
	Set_UInt32( pData, lcbPlcfspaHdr ); // in Ver67 leere Reserve

	Set_UInt32( pData, fcPlcfAtnbkf );
	Set_UInt32( pData, lcbPlcfAtnbkf );
	Set_UInt32( pData, fcPlcfAtnbkl );
	Set_UInt32( pData, lcbPlcfAtnbkl );
	Set_UInt32( pData, fcPms );
	Set_UInt32( pData, lcbPMS );
	Set_UInt32( pData, fcFormFldSttbf );
	Set_UInt32( pData, lcbFormFldSttbf );
	Set_UInt32( pData, fcPlcfendRef );
	Set_UInt32( pData, lcbPlcfendRef );
	Set_UInt32( pData, fcPlcfendTxt );
	Set_UInt32( pData, lcbPlcfendTxt );
	Set_UInt32( pData, fcPlcffldEdn );
	Set_UInt32( pData, lcbPlcffldEdn );
	Set_UInt32( pData, fcPlcfpgdEdn );
	Set_UInt32( pData, lcbPlcfpgdEdn );
	Set_UInt32( pData, fcDggInfo ); // in Ver67 leere Reserve
	Set_UInt32( pData, lcbDggInfo ); // in Ver67 leere Reserve
	Set_UInt32( pData, fcSttbfRMark );
	Set_UInt32( pData, lcbSttbfRMark );
	Set_UInt32( pData, fcSttbfCaption );
	Set_UInt32( pData, lcbSttbfCaption );
	Set_UInt32( pData, fcSttbAutoCaption );
	Set_UInt32( pData, lcbSttbAutoCaption );
	Set_UInt32( pData, fcPlcfwkb );
	Set_UInt32( pData, lcbPlcfwkb );
	Set_UInt32( pData, fcPlcfspl ); // in Ver67 leere Reserve
	Set_UInt32( pData, lcbPlcfspl ); // in Ver67 leere Reserve
	Set_UInt32( pData, fcPlcftxbxTxt );
	Set_UInt32( pData, lcbPlcftxbxTxt );
	Set_UInt32( pData, fcPlcffldTxbx );
	Set_UInt32( pData, lcbPlcffldTxbx );
	Set_UInt32( pData, fcPlcfHdrtxbxTxt );

	rStrm.Write( pDataPtr, fcMin );
	delete[] pDataPtr;
	return 0 == rStrm.GetError();
}


WW8Style::WW8Style(SvStream& rStream, WW8Fib& rFibPara)
    : rFib(rFibPara), rSt(rStream), cstd(0), cbSTDBaseInFile(0),
    stiMaxWhenSaved(0), istdMaxFixedWhenSaved(0), nVerBuiltInNamesWhenSaved(0),
    ftcStandardChpStsh(0), ftcStandardChpCJKStsh(0), ftcStandardChpCTLStsh(0)
{
	nStyleStart = rFib.fcStshf;
	nStyleLen = rFib.lcbStshf;

	rSt.Seek(nStyleStart);

	sal_uInt16 cbStshi = 0;	//	2 bytes	size of the following STSHI structure

	// alte Version ?
	if (rFib.nFib < 67)
		cbStshi = 4;	// -> Laengenfeld fehlt
	else	// neue Version:
		// lies die Laenge der in der Datei gespeicherten Struktur
		rSt >> cbStshi;

	sal_uInt16 nRead = cbStshi;
	do
	{
		sal_uInt16 a16Bit;

		if(  2 > nRead ) break;
		rSt >> cstd;

		if(  4 > nRead ) break;
		rSt >> cbSTDBaseInFile;

		if(  6 > nRead ) break;
		rSt >> a16Bit;
		fStdStylenamesWritten = a16Bit & 0x0001;

		if(  8 > nRead ) break;
		rSt >> stiMaxWhenSaved;

		if( 10 > nRead ) break;
		rSt >> istdMaxFixedWhenSaved;

		if( 12 > nRead ) break;
		rSt >> nVerBuiltInNamesWhenSaved;

		if( 14 > nRead ) break;
		rSt >> ftcStandardChpStsh;

		if( 16 > nRead ) break;
		rSt >> ftcStandardChpCJKStsh;

        if ( 18 > nRead ) break;
		rSt >> ftcStandardChpCTLStsh;

		// ggfs. den Rest ueberlesen
		if( 18 < nRead )
			rSt.SeekRel( nRead-18 );
	}
	while( !this );	// Trick: obiger Block wird genau einmal durchlaufen
		            //   und kann vorzeitig per "break" verlassen werden.

	if( 0 != rSt.GetError() )
	{
		// wie denn nun den Error melden?
	}
}

// Read1STDFixed() liest ein Style ein. Wenn der Style vollstaendig vorhanden
// ist, d.h. kein leerer Slot, dann wird Speicher alloziert und ein Pointer auf
// die ( evtl. mit Nullen aufgefuellten ) STD geliefert. Ist es ein leerer
// Slot, dann wird ein Nullpointer zurueckgeliefert.
WW8_STD* WW8Style::Read1STDFixed( short& rSkip, short* pcbStd )
{
	WW8_STD* pStd = 0;

	sal_uInt16 cbStd;
	rSt >> cbStd;	// lies Laenge

	sal_uInt16 nRead = cbSTDBaseInFile;
	if( cbStd >= cbSTDBaseInFile )
    {
        // Fixed part vollst. vorhanden

		// read fixed part of STD
		pStd = new WW8_STD;
		memset( pStd, 0, sizeof( *pStd ) );

		do
		{
			sal_uInt16 a16Bit;

			if( 2 > nRead ) break;
			rSt >> a16Bit;
			pStd->sti          =        a16Bit & 0x0fff  ;
			pStd->fScratch     = 0 != ( a16Bit & 0x1000 );
			pStd->fInvalHeight = 0 != ( a16Bit & 0x2000 );
			pStd->fHasUpe      = 0 != ( a16Bit & 0x4000 );
			pStd->fMassCopy    = 0 != ( a16Bit & 0x8000 );

			if( 4 > nRead ) break;
			rSt >> a16Bit;
			pStd->sgc      =   a16Bit & 0x000f       ;
			pStd->istdBase = ( a16Bit & 0xfff0 ) >> 4;

			if( 6 > nRead ) break;
			rSt >> a16Bit;
			pStd->cupx     =   a16Bit & 0x000f       ;
			pStd->istdNext = ( a16Bit & 0xfff0 ) >> 4;

			if( 8 > nRead ) break;
			rSt >> pStd->bchUpe;

			// ab Ver8 sollten diese beiden Felder dazukommen:
			if(10 > nRead ) break;
			rSt >> a16Bit;
			pStd->fAutoRedef =   a16Bit & 0x0001       ;
			pStd->fHidden    = ( a16Bit & 0x0002 ) >> 2;

			// man kann nie wissen: vorsichtshalber ueberlesen
			// wir eventuelle Fuellsel, die noch zum BASE-Part gehoeren...
			if( 10 < nRead )
				rSt.SeekRel( nRead-10 );
		}
		while( !this );	// Trick: obiger Block wird genau einmal durchlaufen
						//   und kann vorzeitig per "break" verlassen werden.

		if( (0 != rSt.GetError()) || !nRead )
			DELETEZ( pStd );		// per NULL den Error melden

	  rSkip = cbStd - cbSTDBaseInFile;
	}
	else
	{			// Fixed part zu kurz
		if( cbStd )
			rSt.SeekRel( cbStd );			// ueberlies Reste
		rSkip = 0;
	}
	if( pcbStd )
		*pcbStd = cbStd;
	return pStd;
}



//-----------------------------------------



WW8Fonts::WW8Fonts( SvStream& rSt, WW8Fib& rFib )
{
	// Attention: MacWord-Documents have their Fontnames
	// always in ANSI, even if eStructCharSet == CHARSET_MAC !!
	if( rFib.lcbSttbfffn <= 2 )
	{
		ASSERT( !this, "Fonttabelle kaputt! (rFib.lcbSttbfffn < 2)" );
		pFontA = 0;
		nMax = 0;
		return;
	}

	bool bVer67 = (8 > rFib.nVersion);

	rSt.Seek( rFib.fcSttbfffn );

	// allocate Font Array
	sal_uInt8* pA   = new sal_uInt8[ rFib.lcbSttbfffn - 2 ];
	WW8_FFN* p = (WW8_FFN*)pA;

	if( !bVer67 )
	{
		// bVer8: read the count of strings in nMax
		rSt >> nMax;
	}

	// Ver8:  skip undefined uint16
	// Ver67: skip the herein stored total byte of structure
	//        - we already got that information in rFib.lcbSttbfffn
	rSt.SeekRel( 2 );

	// read all font information
	rSt.Read( pA, rFib.lcbSttbfffn - 2 );

	if( bVer67 )
	{
		// try to figure out how many fonts are defined here
		nMax = 0;
		long nLeft = rFib.lcbSttbfffn - 2;
		for(;;)
		{
			short nNextSiz;

			nNextSiz = p->cbFfnM1 + 1;
			if( nNextSiz > nLeft )
				break;
			nMax++;
			nLeft -= nNextSiz;
			if( nLeft < 1 )		// can we read the given amount of bytes ?
				break;
			// increase p by nNextSiz Bytes
			p = (WW8_FFN *)( ( (sal_uInt8*)p ) + nNextSiz );
		}
	}

	if( nMax )
	{
		// allocate Index Array
		pFontA = new WW8_FFN[ nMax ];
		p = pFontA;

		if( bVer67 )
		{
			WW8_FFN_Ver6* pVer6 = (WW8_FFN_Ver6*)pA;
			sal_uInt8 c2;
			for(sal_uInt16 i=0; i<nMax; ++i, ++p)
			{
				p->cbFfnM1   = pVer6->cbFfnM1;
				c2           = *(((sal_uInt8*)pVer6) + 1);

				p->prg       =  c2 & 0x02;
				p->fTrueType = (c2 & 0x04) >> 2;
				// ein Reserve-Bit ueberspringen
				p->ff        = (c2 & 0x70) >> 4;

				p->wWeight   = SVBT16ToShort( *(SVBT16*)&pVer6->wWeight );
				p->chs       = pVer6->chs;
				p->ibszAlt   = pVer6->ibszAlt;
                /*
                 #i8726# 7- seems to encode the name in the same encoding as
                 the font, e.g load the doc in 97 and save to see the unicode
                 ver of the asian fontnames in that example to confirm.
                 */
                rtl_TextEncoding eEnc = WW8Fib::GetFIBCharset(p->chs);
                if ((eEnc == RTL_TEXTENCODING_SYMBOL) || (eEnc == RTL_TEXTENCODING_DONTKNOW))
                    eEnc = RTL_TEXTENCODING_MS_1252;
				p->sFontname = String(pVer6->szFfn, eEnc);
//				p->sFontname = String(pVer6->szFfn, RTL_TEXTENCODING_MS_1252);
                if (p->ibszAlt)
                {
                    p->sFontname.Append(';');
                    p->sFontname += String(pVer6->szFfn+p->ibszAlt, eEnc);
//						RTL_TEXTENCODING_MS_1252 );
                }
				pVer6 = (WW8_FFN_Ver6*)( ((sal_uInt8*)pVer6) + pVer6->cbFfnM1 + 1 );
			}
		}
		else
		{
			WW8_FFN_Ver8* pVer8 = (WW8_FFN_Ver8*)pA;
			sal_uInt8 c2;
			for(sal_uInt16 i=0; i<nMax; ++i, ++p)
			{
				p->cbFfnM1   = pVer8->cbFfnM1;
				c2			 = *(((sal_uInt8*)pVer8) + 1);

				p->prg       =  c2 & 0x02;
				p->fTrueType = (c2 & 0x04) >> 2;
				// ein Reserve-Bit ueberspringen
				p->ff        = (c2 & 0x70) >> 4;

				p->wWeight   = SVBT16ToShort( *(SVBT16*)&pVer8->wWeight );
				p->chs       = pVer8->chs;
				p->ibszAlt   = pVer8->ibszAlt;

#ifdef __WW8_NEEDS_COPY
				{
					sal_uInt8 nLen = 0x28;
					for( sal_uInt16* pTmp = pVer8->szFfn;
						nLen < pVer8->cbFfnM1 + 1 ; ++pTmp, nLen+=2 )
					{
						*pTmp = SVBT16ToShort( *(SVBT16*)pTmp );
					}
				}
#endif // defined __WW8_NEEDS_COPY

				p->sFontname = pVer8->szFfn;
                if (p->ibszAlt)
                {
                    p->sFontname.Append(';');
                    p->sFontname.Append(pVer8->szFfn+p->ibszAlt);
                }

    nIdxOffset = 0;

	 /*
	  cmc 23/02/2000: This dop.grpfIhdt has a bit set for each special
	  footnote *and endnote!!* seperator,continuation seperator, and
	  continuation notice entry, the documentation does not mention the
	  endnote seperators, the documentation also gets the index numbers
	  backwards when specifying which bits to test. The bottom six bits
	  of this value must be tested and skipped over. Each section's
	  grpfIhdt is then tested for the existence of the appropriate headers
	  and footers, at the end of each section the nIdxOffset must be updated
	  to point to the beginning of the next section's group of headers and
	  footers in this PLCF, UpdateIndex does that task.
	  */
	for( sal_uInt8 nI = 0x1; nI <= 0x20; nI <<= 1 )
		if( nI & rDop.grpfIhdt )				// Bit gesetzt ?
			nIdxOffset++;

	nTextOfs = rFib.ccpText + rFib.ccpFtn;  // Groesse des Haupttextes
                                            // und der Fussnoten
}

bool WW8PLCF_HdFt::GetTextPos(sal_uInt8 grpfIhdt, sal_uInt8 nWhich, WW8_CP& rStart,
    long& rLen)
{
	sal_uInt8 nI = 0x01;
	short nIdx = nIdxOffset;
	while (true)
    {
		if( nI & nWhich )
			break;					    // found
		if( grpfIhdt & nI )
			nIdx++;					    // uninteresting Header / Footer
		nI <<= 1;					    // text next bit
		if( nI > 0x20 )
			return false;		        // not found
	}
									    // nIdx ist HdFt-Index
	WW8_CP nEnd;
	void* pData;

	aPLCF.SetIdx( nIdx );				// Lookup suitable CP
	aPLCF.Get( rStart, nEnd, pData );
	WW8_CP nEnd;
	void* pData;

	aPLCF.SetIdx( nIdx );				// Lookup suitable CP
	aPLCF.Get( rStart, nEnd, pData );
	rLen = nEnd - rStart;
	return true;
}

void WW8PLCF_HdFt::UpdateIndex( sal_uInt8 grpfIhdt )
{
	// Caution: Description is not correct
	for( sal_uInt8 nI = 0x01; nI <= 0x20; nI <<= 1 )
		if( nI & grpfIhdt )
			nIdxOffset++;
}

//-----------------------------------------
//			WW8Dop
//-----------------------------------------

WW8Dop::WW8Dop( SvStream& rSt, sal_Int16 nFib, sal_Int32 nPos, sal_Int32 nSize )
{
    sal_uInt8* pDataPtr = new sal_uInt8[ 500 ];
	sal_uInt8* pData = pDataPtr;

	sal_uInt32 nRead = 500 < nSize ? 500 : nSize;
	rSt.Seek( nPos );
	if( 2 > nSize || nRead != rSt.Read( pData, nRead ))
	{
		memset( &nDataStart, 0,	(&nDataEnd - &nDataStart) );
		nDopError = ERR_SWG_READ_ERROR;		// Error melden
	}
	else
	{
		if( 500 > nRead )
			memset( pData + nRead, 0, 500 - nRead );

		// dann mal die Daten auswerten
		sal_uInt32 a32Bit;
		sal_uInt16 a16Bit;
		sal_uInt8   a8Bit;

		a16Bit = Get_UShort( pData );
		fFacingPages        = 0 != ( a16Bit  &  0x0001 )     ;
		fWidowControl       = 0 != ( a16Bit  &  0x0002 )     ;
		fPMHMainDoc         = 0 != ( a16Bit  &  0x0004 )     ;
		grfSuppression      =      ( a16Bit  &  0x0018 ) >> 3;
		fpc                 =      ( a16Bit  &  0x0060 ) >> 5;
		grpfIhdt            =      ( a16Bit  &  0xff00 ) >> 8;

		a16Bit = Get_UShort( pData );
		rncFtn              =   a16Bit  &  0x0003        ;
		nFtn                = ( a16Bit  & ~0x0003 ) >> 2 ;

		a8Bit = Get_Byte( pData );
		fOutlineDirtySave      = 0 != ( a8Bit  &  0x01   );

		a8Bit = Get_Byte( pData );
		fOnlyMacPics           = 0 != ( a8Bit  &  0x01   );
		fOnlyWinPics           = 0 != ( a8Bit  &  0x02   );
		fLabelDoc              = 0 != ( a8Bit  &  0x04   );
		fHyphCapitals          = 0 != ( a8Bit  &  0x08   );
		fAutoHyphen            = 0 != ( a8Bit  &  0x10   );
		fFormNoFields          = 0 != ( a8Bit  &  0x20   );
		fLinkStyles            = 0 != ( a8Bit  &  0x40   );
		fRevMarking            = 0 != ( a8Bit  &  0x80   );

		a8Bit = Get_Byte( pData );
		fBackup                = 0 != ( a8Bit  &  0x01   );
		fExactCWords           = 0 != ( a8Bit  &  0x02   );
		fPagHidden             = 0 != ( a8Bit  &  0x04   );
		fPagResults            = 0 != ( a8Bit  &  0x08   );
		fLockAtn               = 0 != ( a8Bit  &  0x10   );
		fMirrorMargins         = 0 != ( a8Bit  &  0x20   );
		fReadOnlyRecommended   = 0 != ( a8Bit  &  0x40   );
		fDfltTrueType          = 0 != ( a8Bit  &  0x80   );

		a8Bit = Get_Byte( pData );
		fPagSuppressTopSpacing = 0 != ( a8Bit  &  0x01   );
		fProtEnabled           = 0 != ( a8Bit  &  0x02   );
		fDispFormFldSel        = 0 != ( a8Bit  &  0x04   );
		fRMView                = 0 != ( a8Bit  &  0x08   );
		fRMPrint               = 0 != ( a8Bit  &  0x10   );
		fWriteReservation      = 0 != ( a8Bit  &  0x20   );
		fLockRev               = 0 != ( a8Bit  &  0x40   );
		fEmbedFonts            = 0 != ( a8Bit  &  0x80   );


		a8Bit = Get_Byte( pData );
		copts_fNoTabForInd           = 0 != ( a8Bit  &  0x01   );
		copts_fNoSpaceRaiseLower     = 0 != ( a8Bit  &  0x02   );
		copts_fSupressSpbfAfterPgBrk = 0 != ( a8Bit  &  0x04   );
		copts_fWrapTrailSpaces       = 0 != ( a8Bit  &  0x08   );
		copts_fMapPrintTextColor     = 0 != ( a8Bit  &  0x10   );
		copts_fNoColumnBalance       = 0 != ( a8Bit  &  0x20   );
		copts_fConvMailMergeEsc      = 0 != ( a8Bit  &  0x40   );
		copts_fSupressTopSpacing     = 0 != ( a8Bit  &  0x80   );

		a8Bit = Get_Byte( pData );
		copts_fOrigWordTableRules    = 0 != ( a8Bit  &  0x01   );
		copts_fTransparentMetafiles  = 0 != ( a8Bit  &  0x02   );
		copts_fShowBreaksInFrames    = 0 != ( a8Bit  &  0x04   );
		copts_fSwapBordersFacingPgs  = 0 != ( a8Bit  &  0x08   );

		dxaTab = Get_Short( pData );
		wSpare = Get_UShort( pData );
		dxaHotZ = Get_UShort( pData );
		cConsecHypLim = Get_UShort( pData );
		wSpare2 = Get_UShort( pData );
		dttmCreated = Get_Long( pData );
		dttmRevised = Get_Long( pData );
		dttmLastPrint = Get_Long( pData );
		nRevision = Get_Short( pData );
		tmEdited = Get_Long( pData );
		cWords = Get_Long( pData );
		cCh = Get_Long( pData );
		cPg = Get_Short( pData );
		cParas = Get_Long( pData );

		a16Bit = Get_UShort( pData );
		rncEdn =   a16Bit &  0x0003       ;
		nEdn   = ( a16Bit & ~0x0003 ) >> 2;

		a16Bit = Get_UShort( pData );
		epc            =   a16Bit &  0x0003       ;
		nfcFtnRef      = ( a16Bit &  0x003c ) >> 2;
		nfcEdnRef      = ( a16Bit &  0x03c0 ) >> 6;
		fPrintFormData = 0 != ( a16Bit &  0x0400 );
		fSaveFormData  = 0 != ( a16Bit &  0x0800 );
		fShadeFormData = 0 != ( a16Bit &  0x1000 );
		fWCFtnEdn      = 0 != ( a16Bit &  0x8000 );

		cLines = Get_Long( pData );
		cWordsFtnEnd = Get_Long( pData );
		cChFtnEdn = Get_Long( pData );
		cPgFtnEdn = Get_Short( pData );
		cParasFtnEdn = Get_Long( pData );
		cLinesFtnEdn = Get_Long( pData );
		lKeyProtDoc = Get_Long( pData );

		a16Bit = Get_UShort( pData );
		wvkSaved    =   a16Bit & 0x0007        ;
		wScaleSaved = ( a16Bit & 0x0ff8 ) >> 3 ;
		zkSaved     = ( a16Bit & 0x3000 ) >> 12;
        fRotateFontW6 = ( a16Bit & 0x4000 ) >> 14;
        iGutterPos = ( a16Bit &  0x8000 ) >> 15;
		/*
			bei nFib >= 103 gehts weiter:
		*/
		if( nFib >= 103 )
		{
			a32Bit = Get_ULong( pData );
			fNoTabForInd				= ( a32Bit &  0x00000001 )       ;
			fNoSpaceRaiseLower			= ( a32Bit &  0x00000002 ) >>  1 ;
			fSupressSpbfAfterPageBreak	= ( a32Bit &  0x00000004 ) >>  2 ;
			fWrapTrailSpaces			= ( a32Bit &  0x00000008 ) >>  3 ;
			fMapPrintTextColor			= ( a32Bit &  0x00000010 ) >>  4 ;
			fNoColumnBalance			= ( a32Bit &  0x00000020 ) >>  5 ;
			fConvMailMergeEsc			= ( a32Bit &  0x00000040 ) >>  6 ;
			fSupressTopSpacing			= ( a32Bit &  0x00000080 ) >>  7 ;
			fOrigWordTableRules			= ( a32Bit &  0x00000100 ) >>  8 ;
			fTransparentMetafiles		= ( a32Bit &  0x00000200 ) >>  9 ;
			fShowBreaksInFrames			= ( a32Bit &  0x00000400 ) >> 10 ;
			fSwapBordersFacingPgs		= ( a32Bit &  0x00000800 ) >> 11 ;
			fSuppressTopSpacingMac5		= ( a32Bit &  0x00010000 ) >> 16 ;
			fTruncDxaExpand				= ( a32Bit &  0x00020000 ) >> 17 ;
			fPrintBodyBeforeHdr			= ( a32Bit &  0x00040000 ) >> 18 ;
			fNoLeading					= ( a32Bit &  0x00080000 ) >> 19 ;
			fMWSmallCaps				= ( a32Bit &  0x00200000 ) >> 21 ;

            fUsePrinterMetrics          = ( a32Bit &  0x80000000 ) >> 31 ;
		}

		/*
			bei nFib > 105 gehts weiter:
		*/
		if( nFib > 105 )
		{
			adt = Get_Short( pData );

			doptypography.ReadFromMem(pData);

			memcpy( &dogrid, pData, sizeof( WW8_DOGRID ));
			pData += sizeof( WW8_DOGRID );

			a16Bit = Get_UShort( pData );
			// die untersten 9 Bit sind uninteressant
			fHtmlDoc				= ( a16Bit &  0x0200 ) >>  9 ;
			fSnapBorder				= ( a16Bit &  0x0800 ) >> 11 ;
			fIncludeHeader			= ( a16Bit &  0x1000 ) >> 12 ;
			fIncludeFooter			= ( a16Bit &  0x2000 ) >> 13 ;
			fForcePageSizePag		= ( a16Bit &  0x4000 ) >> 14 ;
			fMinFontSizePag			= ( a16Bit &  0x8000 ) >> 15 ;

			a16Bit = Get_UShort( pData );
			fHaveVersions	= 0 != ( a16Bit  &  0x0001 );
			fAutoVersion	= 0 != ( a16Bit  &  0x0002 );

			pData += 12;

			cChWS = Get_Long( pData );
			cChWSFtnEdn = Get_Long( pData );
			grfDocEvents = Get_Long( pData );

			pData += 4+30+8;

			cDBC = Get_Long( pData );
			cDBCFtnEdn = Get_Long( pData );

			pData += 1 * sizeof( long );

			nfcFtnRef = Get_Short( pData );
			nfcEdnRef = Get_Short( pData );
			hpsZoonFontPag = Get_Short( pData );
			dywDispPag = Get_Short( pData );
		}
	}
	delete[] pDataPtr;
}

WW8Dop::WW8Dop()
{
	// first set everything to a default of 0
	memset( &nDataStart, 0,	(&nDataEnd - &nDataStart) );

	fWidowControl = 1;
	fpc = 1;
	nFtn = 1;
	fOutlineDirtySave = 1;
	fHyphCapitals = 1;
	fBackup = 1;
	fPagHidden = 1;
	fPagResults = 1;
	fDfltTrueType = 1;

    /*
    Writer acts like this all the time at the moment, ideally we need an
    option for these two as well to import word docs that are not like
    this by default
    */
    fNoLeading = 1;
    fUsePrinterMetrics = 1;

	fRMView = 1;
	fRMPrint = 1;
	dxaTab = 0x2d0;
	dxaHotZ = 0x168;
	dttmCreated = 0x45FBAC69;
	dttmRevised = 0x45FBAC69;
	nRevision = 1;
	nEdn = 1;

	epc = 3;
	nfcEdnRef = 2;
	fShadeFormData = 1;

	wvkSaved = 2;
	wScaleSaved = 100;
	zkSaved = 0;

	lvl = 9;
	fIncludeHeader = 1;
	fIncludeFooter = 1;

	cChWS = /**!!**/ 0;
	cChWSFtnEdn = /**!!**/ 0;

	cDBC = /**!!**/ 0;
	cDBCFtnEdn = /**!!**/ 0;
}

sal_uInt32 WW8Dop::GetCompatabilityOptions() const
{
	sal_uInt32 a32Bit = 0;
	if (fNoTabForInd)					a32Bit |= 0x00000001;
	if (fNoSpaceRaiseLower)			    a32Bit |= 0x00000002;
	if (fSupressSpbfAfterPageBreak)	    a32Bit |= 0x00000004;
	if (fWrapTrailSpaces)				a32Bit |= 0x00000008;
	if (fMapPrintTextColor)			    a32Bit |= 0x00000010;
	if (fNoColumnBalance)				a32Bit |= 0x00000020;
	if (fConvMailMergeEsc)				a32Bit |= 0x00000040;
	if (fSupressTopSpacing)			    a32Bit |= 0x00000080;
	if (fOrigWordTableRules)			a32Bit |= 0x00000100;
	if (fTransparentMetafiles)			a32Bit |= 0x00000200;
	if (fShowBreaksInFrames)			a32Bit |= 0x00000400;
	if (fSwapBordersFacingPgs)			a32Bit |= 0x00000800;
	if (fSuppressTopSpacingMac5)		a32Bit |= 0x00010000;
	if (fTruncDxaExpand)				a32Bit |= 0x00020000;
	if (fPrintBodyBeforeHdr)			a32Bit |= 0x00040000;
	if (fNoLeading)					    a32Bit |= 0x00080000;
	if (fMWSmallCaps)					a32Bit |= 0x00200000;
    if (fUsePrinterMetrics)             a32Bit |= 0x80000000;
    return a32Bit;
}

bool WW8Dop::Write(SvStream& rStrm, WW8Fib& rFib) const
{
	sal_Int32 nLen = 8 == rFib.nVersion ? 0x220 : 84;
	rFib.fcDop =  rStrm.Tell();
	rFib.lcbDop = nLen;

	sal_uInt8 aData[ 0x220 ];
	memset( aData, 0, 0x220 );
	sal_uInt8* pData = aData;

	// dann mal die Daten auswerten
	sal_uInt16 a16Bit;
	sal_uInt8   a8Bit;

	a16Bit = 0;
	if (fFacingPages)
        a16Bit |= 0x0001;
	if (fWidowControl)
        a16Bit |= 0x0002;
	if (fPMHMainDoc)
        a16Bit |= 0x0004;
	a16Bit |= ( 0x0018 & (grfSuppression << 3));
	a16Bit |= ( 0x0060 & (fpc << 5));
	a16Bit |= ( 0xff00 & (grpfIhdt << 8));
	Set_UInt16( pData, a16Bit );

	a16Bit = 0;

void WW8DopTypography::WriteToMem(sal_uInt8 *&pData) const
{
	sal_uInt16 a16Bit = fKerningPunct;
	a16Bit |= (iJustification << 1) & 0x0006;
	a16Bit |= (iLevelOfKinsoku << 3) & 0x0018;
	a16Bit |= (f2on1 << 5) & 0x002;
	a16Bit |= (reserved1 << 6) & 0x03C0;
	a16Bit |= (reserved2 << 10) & 0xFC00;
	Set_UInt16(pData,a16Bit);

	Set_UInt16(pData,cchFollowingPunct);
	Set_UInt16(pData,cchLeadingPunct);

	sal_Int16 i;
	for (i=0; i < nMaxFollowing; ++i)
		Set_UInt16(pData,rgxchFPunct[i]);
	for (i=0; i < nMaxLeading; ++i)
		Set_UInt16(pData,rgxchLPunct[i]);
}

sal_uInt16 WW8DopTypography::GetConvertedLang() const
{
	sal_uInt16 nLang;
	//I have assumed peoples republic/taiwan == simplified/traditional

	//This isn't a documented issue, so we might have it all wrong,
	//i.e. i.e. whats with the powers of two ?

	/*
	#84082#

int wwSprmParser::CountSprms(const sal_uInt8* pSp, long nSprmSiz,
    const wwSprmSequence* pIgnoreSprms) const
{
    sal_uInt16 nMySprms = 0;
    sal_uInt16 i=0;
    while (i+1+mnDelta < nSprmSiz)
    {
        sal_uInt16 nSpId = GetSprmId(pSp);

        if( !nSpId )
            break;

        sal_uInt16 nSpLen = GetSprmSize(nSpId, pSp);
        // increase pointers so to point to next sprm
        i += nSpLen;
        pSp += nSpLen;

        if (!pIgnoreSprms || !pIgnoreSprms->search(nSpId))
            ++nMySprms;
    }
    return nMySprms;
}

// one or two bytes at the beginning at the sprm id
sal_uInt16 wwSprmParser::GetSprmId(const sal_uInt8* pSp) const
{
    ASSERT_RET_ON_FAIL(pSp, "Why GetSprmId with pSp of 0", 0);

	sal_uInt16 nId = 0;
    switch (mnVersion)	// 6 stands for "6 OR 7",  7 stands for "ONLY 7"
    {
        case 6:
        case 7:
            nId = *pSp;
            if (0x0100 < nId)
                nId = 0;
            break;
        default:
        case 8:
            nId = SVBT16ToShort(pSp);
            if (0x0800 > nId)
                nId = 0;
            break;
    }
	return nId;
}

// with tokens and length byte
sal_uInt16 wwSprmParser::GetSprmSize(sal_uInt16 nId, const sal_uInt8* pSprm) const
{
    return GetSprmTailLen(nId, pSprm) + 1 + mnDelta + SprmDataOfs(nId);
}

sal_uInt8 wwSprmParser::SprmDataOfs(sal_uInt16 nId) const
{
    return GetSprmInfo(nId).nVari;
}

sal_uInt16 wwSprmParser::DistanceToData(sal_uInt16 nId) const
{
	return 1 + mnDelta + SprmDataOfs(nId);
}

SEPr::SEPr() :
    bkc(2), fTitlePage(0), fAutoPgn(0), nfcPgn(0), fUnlocked(0), cnsPgn(0),
    fPgnRestart(0), fEndNote(1), lnc(0), grpfIhdt(0), nLnnMod(0), dxaLnn(0),
    dxaPgn(720), dyaPgn(720), fLBetween(0), vjc(0), dmBinFirst(0),
    dmBinOther(0), dmPaperReq(0), fPropRMark(0), ibstPropRMark(0),
    dttmPropRMark(0), dxtCharSpace(0), dyaLinePitch(0), clm(0), reserved1(0),
    dmOrientPage(0), iHeadingPgn(0), pgnStart(1), lnnMin(0), wTextFlow(0),
    reserved2(0), pgbApplyTo(0), pgbPageDepth(0), pgbOffsetFrom(0),
    xaPage(12242), yaPage(15842), xaPageNUp(12242), yaPageNUp(15842),
    dxaLeft(1800), dxaRight(1800), dyaTop(1440), dyaBottom(1440), dzaGutter(0),
    dyaHdrTop(720), dyaHdrBottom(720), ccolM1(0), fEvenlySpaced(1),
    reserved3(0), fBiDi(0), fFacingCol(0), fRTLGutter(0), fRTLAlignment(0),
    dxaColumns(720), dxaColumnWidth(0), dmOrientFirst(0), fLayout(0),
    reserved4(0)
{
    memset(rgdxaColumnWidthSpacing, 0, sizeof(rgdxaColumnWidthSpacing));
}

/* vi:set tabstop=4 shiftwidth=4 expandtab: */
