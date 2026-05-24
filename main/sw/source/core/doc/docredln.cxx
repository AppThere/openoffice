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


#include <hintids.hxx>
#include <tools/shl.hxx>
#include <svl/itemiter.hxx>
#include <sfx2/app.hxx>
#include <editeng/colritem.hxx>
#include <editeng/udlnitem.hxx>
#include <editeng/crsditem.hxx>
#include <swmodule.hxx>
#include <doc.hxx>
#include <IDocumentUndoRedo.hxx>
#include <docary.hxx>
#include <ndtxt.hxx>
#include <redline.hxx>
#include <swundo.hxx>
#include <UndoCore.hxx>
#include <UndoRedline.hxx>
#include <hints.hxx>
#include <pamtyp.hxx>
#include <poolfmt.hxx>
#include <viewsh.hxx>
#include <rootfrm.hxx>

#include <comcore.hrc>

using namespace com::sun::star;

TYPEINIT1(SwRedlineHint, SfxHint);

#ifndef DBG_UTIL

	#define _CHECK_REDLINE( pDoc )
    #define _DEBUG_REDLINE( pDoc )

#else

#define _ERROR_PREFIX "redline table corrupted: "

    // helper function for lcl_CheckRedline
    // 1. make sure that pPos->nContent points into pPos->nNode
    //    (or into the 'special' no-content-node-IndexReg)
    // 2. check that position is valid and doesn't point behind text
    void lcl_CheckPosition( const SwPosition* pPos )
    {
        SwPosition aComparePos( *pPos );
        aComparePos.nContent.Assign(
            aComparePos.nNode.GetNode().GetCntntNode(), 0 );
        DBG_ASSERT( pPos->nContent.GetIdxReg() ==
                    aComparePos.nContent.GetIdxReg(),
                    _ERROR_PREFIX "illegal position" );

        SwTxtNode* pTxtNode = pPos->nNode.GetNode().GetTxtNode();
        if( pTxtNode == NULL )
        {
            DBG_ASSERT( pPos->nContent == 0,
                        _ERROR_PREFIX "non-text-node with content" );
        }
        else
        {
            DBG_ASSERT( pPos->nContent >= 0  &&
                        pPos->nContent <= pTxtNode->Len(),
                        _ERROR_PREFIX "index behind text" );
        }
    }

    void lcl_CheckPam( const SwPaM* pPam )
    {
        DBG_ASSERT( pPam != NULL, _ERROR_PREFIX "illegal argument" );
        lcl_CheckPosition( pPam->GetPoint() );
        lcl_CheckPosition( pPam->GetMark() );
    }


	#define _CHECK_REDLINE( pDoc ) lcl_CheckRedline( pDoc );
	#define _DEBUG_REDLINE( pDoc ) lcl_DebugRedline( pDoc );

#endif

SV_IMPL_OP_PTRARR_SORT( _SwRedlineTbl, SwRedlinePtr )


void SwDoc::SetRedlineMode( RedlineMode_t eMode )
{
	if( eRedlineMode != eMode )
	{
		if( (nsRedlineMode_t::REDLINE_SHOW_MASK & eRedlineMode) != (nsRedlineMode_t::REDLINE_SHOW_MASK & eMode)
			|| 0 == (nsRedlineMode_t::REDLINE_SHOW_MASK & eMode) )
		{
			bool bSaveInXMLImportFlag = IsInXMLImport();
			SetInXMLImport( false );
			// und dann alles verstecken, anzeigen
			void (SwRedline::*pFnc)( sal_uInt16 ) = 0;

			switch( nsRedlineMode_t::REDLINE_SHOW_MASK & eMode )
			{
            case nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE :
				pFnc = &SwRedline::Show;
				break;
			case nsRedlineMode_t::REDLINE_SHOW_INSERT:
				pFnc = &SwRedline::Hide;
				break;
			case nsRedlineMode_t::REDLINE_SHOW_DELETE:
				pFnc = &SwRedline::ShowOriginal;
				break;

    return IDocumentRedlineAccess::IsRedlineOn(eRedlineMode);
    return (nsRedlineMode_t::REDLINE_IGNORE & eRedlineMode);
    eRedlineMode = eMode;
}


bool SwDoc::IsRedlineMove() const
{
    return mbIsRedlineMove;
}

void SwDoc::SetRedlineMove(bool bFlag)
{
    mbIsRedlineMove = bFlag;
}

const uno::Sequence <sal_Int8>& SwDoc::GetRedlinePassword() const
{
    return aRedlinePasswd;
}

#ifdef DEBUG
bool CheckPosition( const SwPosition* pStt, const SwPosition* pEnd )
{
    int nError = 0;
    SwNode* pSttNode = &pStt->nNode.GetNode();
    SwNode* pEndNode = &pEnd->nNode.GetNode();
    SwNode* pSttTab = pSttNode->StartOfSectionNode()->FindTableNode();
    SwNode* pEndTab = pEndNode->StartOfSectionNode()->FindTableNode();
    SwNode* pSttStart = pSttNode;
    while( pSttStart && (!pSttStart->IsStartNode() || pSttStart->IsSectionNode() ||
        pSttStart->IsTableNode() ) )
        pSttStart = pSttStart->StartOfSectionNode();
    SwNode* pEndStart = pEndNode;
    while( pEndStart && (!pEndStart->IsStartNode() || pEndStart->IsSectionNode() ||
        pEndStart->IsTableNode() ) )
        pEndStart = pEndStart->StartOfSectionNode();
    if( pSttTab != pEndTab )
        nError = 1;
    if( !pSttTab && pSttStart != pEndStart )
        nError |= 2;
    if( nError )
        nError += 10;
    return nError != 0;
}
#endif


void SwDoc::CompressRedlines()
{
	_CHECK_REDLINE( this )

	void (SwRedline::*pFnc)(sal_uInt16) = 0;
    switch( nsRedlineMode_t::REDLINE_SHOW_MASK & eRedlineMode )
	{
    case nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE:
		pFnc = &SwRedline::Show;
		break;
    case nsRedlineMode_t::REDLINE_SHOW_INSERT:
		pFnc = &SwRedline::Hide;
		break;
	}

	// versuche gleiche zusammenzufassen
	for( sal_uInt16 n = 1; n < pRedlineTbl->Count(); ++n )
	{
		SwRedline* pPrev = (*pRedlineTbl)[ n-1 ],
					* pCur = (*pRedlineTbl)[ n ];
		const SwPosition* pPrevStt = pPrev->Start(),
						* pPrevEnd = pPrevStt == pPrev->GetPoint()
							? pPrev->GetMark() : pPrev->GetPoint();
		const SwPosition* pCurStt = pCur->Start(),
						* pCurEnd = pCurStt == pCur->GetPoint()
							? pCur->GetMark() : pCur->GetPoint();
	}
	_CHECK_REDLINE( this )
}

bool SwDoc::SplitRedline( const SwPaM& rRange )
{
	sal_Bool bChg = sal_False;
	sal_uInt16 n = 0;
	const SwPosition* pStt = rRange.Start(),
				  * pEnd = pStt == rRange.GetPoint() ? rRange.GetMark()
													 : rRange.GetPoint();
	GetRedline( *pStt, &n );
	for( ; n < pRedlineTbl->Count() ; ++n )
	{
		SwRedline* pTmp = (*pRedlineTbl)[ n ];
		SwPosition* pTStt = pTmp->Start(),
				  * pTEnd = pTStt == pTmp->GetPoint() ? pTmp->GetMark()
													  : pTmp->GetPoint();
		if( *pTStt <= *pStt && *pStt <= *pTEnd &&
			*pTStt <= *pEnd && *pEnd <= *pTEnd )
		{
			bChg = sal_True;
			int nn = 0;
			if( *pStt == *pTStt )
				nn += 1;
			if( *pEnd == *pTEnd )
				nn += 2;

			SwRedline* pNew = 0;
			switch( nn )
			{
			case 0:
				pNew = new SwRedline( *pTmp );
				pTmp->SetEnd( *pStt, pTEnd );
				pNew->SetStart( *pEnd );
				break;

			case 1:
				*pTStt = *pEnd;
				break;

			case 2:
				*pTEnd = *pStt;
				break;

			case 3:
				pTmp->InvalidateRange();
				pRedlineTbl->DeleteAndDestroy( n-- );
				pTmp = 0;
				break;
			}
			if( pTmp && !pTmp->HasValidRange() )
			{
				// neu einsortieren
				pRedlineTbl->Remove( n );
				pRedlineTbl->Insert( pTmp, n );
			}
			if( pNew )
				pRedlineTbl->Insert( pNew, n );
		}
		else if( *pEnd < *pTStt )
			break;
	}
	return bChg;
}

bool SwDoc::DeleteRedline( const SwPaM& rRange, bool bSaveInUndo,
							sal_uInt16 nDelType )
{
    if( nsRedlineMode_t::REDLINE_IGNOREDELETE_REDLINES & eRedlineMode ||
		!rRange.HasMark() || *rRange.GetMark() == *rRange.GetPoint() )
		return sal_False;

	sal_Bool bChg = sal_False;

    if (bSaveInUndo && GetIDocumentUndoRedo().DoesUndo())
    {
		SwUndoRedline* pUndo = new SwUndoRedline( UNDO_REDLINE, rRange );
		if( pUndo->GetRedlSaveCount() )
        {
            GetIDocumentUndoRedo().AppendUndo(pUndo);
        }
        else
			delete pUndo;
	}

	const SwPosition* pStt = rRange.Start(),
					* pEnd = pStt == rRange.GetPoint() ? rRange.GetMark()
													   : rRange.GetPoint();
	sal_uInt16 n = 0;
	GetRedline( *pStt, &n );
	for( ; n < pRedlineTbl->Count() ; ++n )
	{
		SwRedline* pRedl = (*pRedlineTbl)[ n ];
		if( USHRT_MAX != nDelType && nDelType != pRedl->GetType() )
			continue;

		SwPosition* pRStt = pRedl->Start(),
				  * pREnd = pRStt == pRedl->GetPoint() ? pRedl->GetMark()
													   : pRedl->GetPoint();
		sal_Bool bDel = sal_False;
		switch( ComparePosition( *pStt, *pEnd, *pRStt, *pREnd ) )
		{
		case POS_EQUAL:
		case POS_OUTSIDE:
			bDel = sal_True;
			break;

		case POS_OVERLAP_BEFORE:
			if( *pEnd == *pREnd )
				bDel = sal_True;
			else
			{
				pRedl->InvalidateRange();
				pRedl->SetStart( *pEnd, pRStt );
				// neu einsortieren
				pRedlineTbl->Remove( n );
				pRedlineTbl->Insert( pRedl );
				--n;
			}
			break;

		case POS_OVERLAP_BEHIND:
			if( *pStt == *pRStt )
				bDel = sal_True;
			else
			{
				pRedl->InvalidateRange();
				pRedl->SetEnd( *pStt, pREnd );
				if( !pRedl->HasValidRange() )
				{
					// neu einsortieren
					pRedlineTbl->Remove( n );
					pRedlineTbl->Insert( pRedl );
					--n;
				}
			}
			break;

		case POS_INSIDE:
			{
				// der muss gesplittet werden
				pRedl->InvalidateRange();
				if( *pRStt == *pStt )
				{
					pRedl->SetStart( *pEnd, pRStt );
					// neu einsortieren
					pRedlineTbl->Remove( n );
					pRedlineTbl->Insert( pRedl );
					--n;
				}
				else
				{
					SwRedline* pCpy;
					if( *pREnd != *pEnd )
					{
						pCpy = new SwRedline( *pRedl );
						pCpy->SetStart( *pEnd );
					}
					else
						pCpy = 0;
					pRedl->SetEnd( *pStt, pREnd );
					if( !pRedl->HasValidRange() )
					{
						// neu einsortieren
						pRedlineTbl->Remove( pRedlineTbl->GetPos( pRedl ));
						pRedlineTbl->Insert( pRedl );
						--n;
					}
					if( pCpy )
						pRedlineTbl->Insert( pCpy );
				}
			}
			break;

		case POS_COLLIDE_END:
		case POS_BEFORE:
			n = pRedlineTbl->Count();
			break;
		default:
			break;
		}

		if( bDel )
		{
			pRedl->InvalidateRange();
			pRedlineTbl->DeleteAndDestroy( n-- );
			bChg = sal_True;
		}
	}

	if( bChg )
		SetModified();

	return bChg;
}

bool SwDoc::DeleteRedline( const SwStartNode& rNode, bool bSaveInUndo,
							sal_uInt16 nDelType )
{
	SwPaM aTemp(*rNode.EndOfSectionNode(), rNode);
	return DeleteRedline(aTemp, bSaveInUndo, nDelType);
}

sal_uInt16 SwDoc::GetRedlinePos( const SwNode& rNd, sal_uInt16 nType ) const
{
	const sal_uLong nNdIdx = rNd.GetIndex();
	for( sal_uInt16 n = 0; n < pRedlineTbl->Count() ; ++n )
	{
		const SwRedline* pTmp = (*pRedlineTbl)[ n ];
		sal_uLong nPt = pTmp->GetPoint()->nNode.GetIndex(),
			  nMk = pTmp->GetMark()->nNode.GetIndex();
		if( nPt < nMk ) { long nTmp = nMk; nMk = nPt; nPt = nTmp; }

		if( ( USHRT_MAX == nType || nType == pTmp->GetType()) &&
			nMk <= nNdIdx && nNdIdx <= nPt )
			return n;

		if( nMk > nNdIdx )
			break;
	}
	return USHRT_MAX;
}

const SwRedline* SwDoc::GetRedline( const SwPosition& rPos,
									sal_uInt16* pFndPos ) const
{
	sal_uInt16 nO = pRedlineTbl->Count(), nM, nU = 0;
	if( nO > 0 )
	{
		nO--;
		while( nU <= nO )
		{
			nM = nU + ( nO - nU ) / 2;
			const SwRedline* pRedl = (*pRedlineTbl)[ nM ];
			const SwPosition* pStt = pRedl->Start();
			const SwPosition* pEnd = pStt == pRedl->GetPoint()
										? pRedl->GetMark()
										: pRedl->GetPoint();
			if( pEnd == pStt
					? *pStt == rPos
					: ( *pStt <= rPos && rPos < *pEnd ) )
			{
                /* #107318# returned wrong redline ???*/
				while( nM && rPos == *(*pRedlineTbl)[ nM - 1 ]->End() &&
                    rPos == *(*pRedlineTbl)[ nM - 1 ]->Start() )
				{
					--nM;
					pRedl = (*pRedlineTbl)[ nM ];
				}

				if( pFndPos )
					*pFndPos = nM;
				return pRedl;
			}
			else if( *pEnd <= rPos )
				nU = nM + 1;
			else if( nM == 0 )
			{
				if( pFndPos )
					*pFndPos = nU;
				return 0;
			}
			else
				nO = nM - 1;
		}
	}
	if( pFndPos )
		*pFndPos = nU;
	return 0;
}

typedef sal_Bool (*Fn_AcceptReject)( SwRedlineTbl& rArr, sal_uInt16& rPos,
						sal_Bool bCallDelete,
						const SwPosition* pSttRng,
						const SwPosition* pEndRng);




const SwRedline* lcl_FindCurrRedline( const SwPosition& rSttPos,
										sal_uInt16& rPos,
										sal_Bool bNext = sal_True )
{
	const SwRedline* pFnd = 0;
	const SwRedlineTbl& rArr = rSttPos.nNode.GetNode().GetDoc()->GetRedlineTbl();
	for( ; rPos < rArr.Count() ; ++rPos )
	{
		const SwRedline* pTmp = rArr[ rPos ];
		if( pTmp->HasMark() && pTmp->IsVisible() )
		{
			const SwPosition* pRStt = pTmp->Start(),
					  * pREnd = pRStt == pTmp->GetPoint() ? pTmp->GetMark()
														  : pTmp->GetPoint();
			if( bNext ? *pRStt <= rSttPos : *pRStt < rSttPos )
			{
				if( bNext ? *pREnd > rSttPos : *pREnd >= rSttPos )
				{
					pFnd = pTmp;
					break;
				}
			}
			else
				break;
		}
	}
	return pFnd;
}




bool SwDoc::AcceptRedline( sal_uInt16 nPos, bool bCallDelete )
{
	sal_Bool bRet = sal_False;

	// aufjedenfall auf sichtbar umschalten
    if( (nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE) !=
        (nsRedlineMode_t::REDLINE_SHOW_MASK & eRedlineMode) )
      SetRedlineMode( (RedlineMode_t)(nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE | eRedlineMode));

	SwRedline* pTmp = (*pRedlineTbl)[ nPos ];
	if( pTmp->HasMark() && pTmp->IsVisible() )
	{
        if (GetIDocumentUndoRedo().DoesUndo())
        {
            // #111827#
            SwRewriter aRewriter;

            aRewriter.AddRule(UNDO_ARG1, pTmp->GetDescr());
            GetIDocumentUndoRedo().StartUndo(UNDO_ACCEPT_REDLINE, &aRewriter);
        }


		if( bRet )
		{
			CompressRedlines();
			SetModified();
		}

        if (GetIDocumentUndoRedo().DoesUndo())
        {
            GetIDocumentUndoRedo().EndUndo(UNDO_END, 0);
        }
	}
	return bRet;
}

bool SwDoc::AcceptRedline( const SwPaM& rPam, bool bCallDelete )
{
	// aufjedenfall auf sichtbar umschalten
    if( (nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE) !=
        (nsRedlineMode_t::REDLINE_SHOW_MASK & eRedlineMode) )
      SetRedlineMode( (RedlineMode_t)(nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE | eRedlineMode));

	// die Selektion steht nur im ContentBereich. Wenn es aber Redlines
	// davor oder dahinter auf nicht ContentNodes stehen, dann erweiter die
	// die Selection auf diese
	SwPaM aPam( *rPam.GetMark(), *rPam.GetPoint() );
	lcl_AdjustRedlineRange( aPam );

    if (GetIDocumentUndoRedo().DoesUndo())
    {
        GetIDocumentUndoRedo().StartUndo( UNDO_ACCEPT_REDLINE, NULL );
        GetIDocumentUndoRedo().AppendUndo( new SwUndoAcceptRedline( aPam ));
    }

    // #111827#
	int nRet = lcl_AcceptRejectRedl( lcl_AcceptRedline, *pRedlineTbl,
                                     bCallDelete, aPam );
	if( nRet > 0 )
	{
		CompressRedlines();
		SetModified();
	}
    if (GetIDocumentUndoRedo().DoesUndo())
    {
        // #111827#
        String aTmpStr;

        {
            SwRewriter aRewriter;
            aRewriter.AddRule(UNDO_ARG1, String::CreateFromInt32(nRet));
            aTmpStr = aRewriter.Apply(String(SW_RES(STR_N_REDLINES)));
        }

        SwRewriter aRewriter;
        aRewriter.AddRule(UNDO_ARG1, aTmpStr);

        GetIDocumentUndoRedo().EndUndo( UNDO_ACCEPT_REDLINE, &aRewriter );
    }
	return nRet != 0;
}

bool SwDoc::RejectRedline( sal_uInt16 nPos, bool bCallDelete )
{
	sal_Bool bRet = sal_False;

	// aufjedenfall auf sichtbar umschalten
    if( (nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE) !=
        (nsRedlineMode_t::REDLINE_SHOW_MASK & eRedlineMode) )
      SetRedlineMode( (RedlineMode_t)(nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE | eRedlineMode));

	SwRedline* pTmp = (*pRedlineTbl)[ nPos ];
	if( pTmp->HasMark() && pTmp->IsVisible() )
	{
        if (GetIDocumentUndoRedo().DoesUndo())
        {
            // #111827#
            SwRewriter aRewriter;

            aRewriter.AddRule(UNDO_ARG1, pTmp->GetDescr());
            GetIDocumentUndoRedo().StartUndo(UNDO_REJECT_REDLINE, &aRewriter);
        }

		int nLoopCnt = 2;
		sal_uInt16 nSeqNo = pTmp->GetSeqNo();

		do {

            if (GetIDocumentUndoRedo().DoesUndo())
            {
                SwUndo *const pUndo( new SwUndoRejectRedline( *pTmp ) );
                GetIDocumentUndoRedo().AppendUndo(pUndo);
            }

			bRet |= lcl_RejectRedline( *pRedlineTbl, nPos, bCallDelete );

			if( nSeqNo )
			{
				if( USHRT_MAX == nPos )
					nPos = 0;
				sal_uInt16 nFndPos = 2 == nLoopCnt
									? pRedlineTbl->FindNextSeqNo( nSeqNo, nPos )
									: pRedlineTbl->FindPrevSeqNo( nSeqNo, nPos );
				if( USHRT_MAX != nFndPos || ( 0 != ( --nLoopCnt ) &&
					USHRT_MAX != ( nFndPos =
							pRedlineTbl->FindPrevSeqNo( nSeqNo, nPos ))) )
					pTmp = (*pRedlineTbl)[ nPos = nFndPos ];
				else
					nLoopCnt = 0;
			}
			else
				nLoopCnt = 0;

		} while( nLoopCnt );

		if( bRet )
		{
			CompressRedlines();
			SetModified();
		}

        if (GetIDocumentUndoRedo().DoesUndo())
        {
            GetIDocumentUndoRedo().EndUndo(UNDO_END, 0);
        }
	}
	return bRet;
}


const SwRedline* SwDoc::SelNextRedline( SwPaM& rPam ) const
{
	rPam.DeleteMark();
	rPam.SetMark();

	SwPosition& rSttPos = *rPam.GetPoint();
	SwPosition aSavePos( rSttPos );
	sal_Bool bRestart;

	// sollte die StartPos auf dem letzen gueligen ContentNode stehen,
	// dann aufjedenfall das naechste Redline nehmen
	sal_uInt16 n = 0;
	const SwRedline* pFnd = lcl_FindCurrRedline( rSttPos, n, sal_True );
	if( pFnd )
	{
		const SwPosition* pEnd = pFnd->End();
		if( !pEnd->nNode.GetNode().IsCntntNode() )
		{
			SwNodeIndex aTmp( pEnd->nNode );
			SwCntntNode* pCNd = GetNodes().GoPrevSection( &aTmp );
			if( !pCNd || ( aTmp == rSttPos.nNode &&
				pCNd->Len() == rSttPos.nContent.GetIndex() ))
				pFnd = 0;
		}
		if( pFnd )
			rSttPos = *pFnd->End();
	}

	do {
		bRestart = sal_False;

		for( ; !pFnd && n < pRedlineTbl->Count(); ++n )
		{
			pFnd = (*pRedlineTbl)[ n ];
			if( pFnd->HasMark() && pFnd->IsVisible() )
			{
				*rPam.GetMark() = *pFnd->Start();
				rSttPos = *pFnd->End();
				break;
			}
			else
				pFnd = 0;
		}

		if( pFnd )
		{
			// alle vom gleichen Typ und Author, die hinter einander liegen
			// zu einer Selektion zusammenfassen.
			const SwPosition* pPrevEnd = pFnd->End();
			while( ++n < pRedlineTbl->Count() )
			{
				const SwRedline* pTmp = (*pRedlineTbl)[ n ];
				if( pTmp->HasMark() && pTmp->IsVisible() )
				{
					const SwPosition *pRStt;
					if( pFnd->GetType() == pTmp->GetType() &&
						pFnd->GetAuthor() == pTmp->GetAuthor() &&
						( *pPrevEnd == *( pRStt = pTmp->Start() ) ||
						  IsPrevPos( *pPrevEnd, *pRStt )) )
					{
						pPrevEnd = pTmp->End();
						rSttPos = *pPrevEnd;
					}
					else
						break;
				}
			}
		}

		if( pFnd )
		{
			const SwRedline* pSaveFnd = pFnd;

			SwCntntNode* pCNd;
			SwNodeIndex* pIdx = &rPam.GetMark()->nNode;
			if( !pIdx->GetNode().IsCntntNode() &&
				0 != ( pCNd = GetNodes().GoNextSection( pIdx )) )
			{
				if( *pIdx <= rPam.GetPoint()->nNode )
					rPam.GetMark()->nContent.Assign( pCNd, 0 );
				else
					pFnd = 0;
			}

			if( pFnd )
			{
				pIdx = &rPam.GetPoint()->nNode;
				if( !pIdx->GetNode().IsCntntNode() &&
					0 != ( pCNd = GetNodes().GoPrevSection( pIdx )) )
				{
					if( *pIdx >= rPam.GetMark()->nNode )
						rPam.GetPoint()->nContent.Assign( pCNd, pCNd->Len() );
					else
						pFnd = 0;
				}
			}

			if( !pFnd || *rPam.GetMark() == *rPam.GetPoint() )
			{
				if( n < pRedlineTbl->Count() )
				{
					bRestart = sal_True;
					*rPam.GetPoint() = *pSaveFnd->End();
				}
				else
				{
					rPam.DeleteMark();
					*rPam.GetPoint() = aSavePos;
				}
				pFnd = 0;
			}
		}
	} while( bRestart );

	return pFnd;
}


// Kommentar am Redline setzen
bool SwDoc::SetRedlineComment( const SwPaM& rPaM, const String& rS )
{
	sal_Bool bRet = sal_False;
	const SwPosition* pStt = rPaM.Start(),
					* pEnd = pStt == rPaM.GetPoint() ? rPaM.GetMark()
													 : rPaM.GetPoint();
	sal_uInt16 n = 0;
	if( lcl_FindCurrRedline( *pStt, n, sal_True ) )
	{
		for( ; n < pRedlineTbl->Count(); ++n )
		{
			bRet = sal_True;
			SwRedline* pTmp = (*pRedlineTbl)[ n ];
			if( pStt != pEnd && *pTmp->Start() > *pEnd )
				break;

			pTmp->SetComment( rS );
			if( *pTmp->End() >= *pEnd )
				break;
		}
	}
	if( bRet )
		SetModified();

	return bRet;
}

// legt gebenenfalls einen neuen Author an
sal_uInt16 SwDoc::GetRedlineAuthor()
{
	return SW_MOD()->GetRedlineAuthor();
}

	// fuer die Reader usw. - neuen Author in die Tabelle eintragen
sal_uInt16 SwDoc::InsertRedlineAuthor( const String& rNew )
{
	return SW_MOD()->InsertRedlineAuthor(rNew);
}

void SwDoc::UpdateRedlineAttr()
{
	const SwRedlineTbl& rTbl = GetRedlineTbl();
	for( sal_uInt16 n = 0; n < rTbl.Count(); ++n )
	{
		SwRedline* pRedl = rTbl[ n ];
		if( pRedl->IsVisible() )
			pRedl->InvalidateRange();
	}
}

	// setze Kommentar-Text fuers Redline, das dann per AppendRedline
	// hereinkommt. Wird vom Autoformat benutzt. 0-Pointer setzt den Modus
	// wieder zurueck. Pointer wird nicht kopiert, muss also gueltig bleiben!
void SwDoc::SetAutoFmtRedlineComment( const String* pTxt, sal_uInt16 nSeqNo )
{
	mbIsAutoFmtRedline = 0 != pTxt;
	if( pTxt )
	{
		if( !pAutoFmtRedlnComment )
			pAutoFmtRedlnComment = new String( *pTxt );
		else
			*pAutoFmtRedlnComment = *pTxt;
	}
	else if( pAutoFmtRedlnComment )
		delete pAutoFmtRedlnComment, pAutoFmtRedlnComment = 0;

	nAutoFmtRedlnCommentNo = nSeqNo;
}


/* */

sal_Bool SwRedlineTbl::Insert( SwRedlinePtr& p, sal_Bool bIns )
{
	sal_Bool bRet = sal_False;
	if( p->HasValidRange() )
	{
		bRet = _SwRedlineTbl::Insert( p );
		p->CallDisplayFunc();
	}
	else if( bIns )
		bRet = InsertWithValidRanges( p );
	else
	{
		ASSERT( sal_False, "Redline: wrong area" );
	}
	return bRet;
}

sal_Bool SwRedlineTbl::Insert( SwRedlinePtr& p, sal_uInt16& rP, sal_Bool bIns )
{
	sal_Bool bRet = sal_False;
	if( p->HasValidRange() )
	{
		bRet = _SwRedlineTbl::Insert( p, rP );
		p->CallDisplayFunc();
	}
	else if( bIns )
		bRet = InsertWithValidRanges( p, &rP );
	else
	{
		ASSERT( sal_False, "Redline: wrong area" );
	}
	return bRet;
}

sal_Bool SwRedlineTbl::InsertWithValidRanges( SwRedlinePtr& p, sal_uInt16* pInsPos )
{

	SwRedline* pNew = 0;
	sal_uInt16 nInsPos;

	if( aNewStt < *pEnd )
		do {
			if( !pNew )
				pNew = new SwRedline( p->GetRedlineData(), aNewStt );
			else
			{
				pNew->DeleteMark();
				*pNew->GetPoint() = aNewStt;
			}

			pNew->SetMark();
			GoEndSection( pNew->GetPoint() );
            // i60396: If the redlines starts before a table but the table is the last member
            // of the section, the GoEndSection will end inside the table.
            // This will result in an incorrect redline, so we've to go back
            SwNode* pTab = pNew->GetPoint()->nNode.GetNode().StartOfSectionNode()->FindTableNode();
            // We end in a table when pTab != 0
            if( pTab && !pNew->GetMark()->nNode.GetNode().StartOfSectionNode()->FindTableNode() )
            { // but our Mark was outside the table => Correction
                do
                {
                    // We want to be before the table
                    *pNew->GetPoint() = SwPosition(*pTab);
                    pC = GoPreviousNds( &pNew->GetPoint()->nNode, sal_False ); // here we are.
                    if( pC )
                        pNew->GetPoint()->nContent.Assign( pC, 0 );
                    pTab = pNew->GetPoint()->nNode.GetNode().StartOfSectionNode()->FindTableNode();
                }while( pTab ); // If there is another table we have to repeat our step backwards
            }

			if( *pNew->GetPoint() > *pEnd )
			{
				pC = 0;
				if( aNewStt.nNode != pEnd->nNode )
					do {
						SwNode& rCurNd = aNewStt.nNode.GetNode();
						if( rCurNd.IsStartNode() )
						{
							if( rCurNd.EndOfSectionIndex() < pEnd->nNode.GetIndex() )
								aNewStt.nNode = *rCurNd.EndOfSectionNode();
							else
								break;
						}
						else if( rCurNd.IsCntntNode() )
							pC = rCurNd.GetCntntNode();
						aNewStt.nNode++;
					} while( aNewStt.nNode.GetIndex() < pEnd->nNode.GetIndex() );

				if( aNewStt.nNode == pEnd->nNode )
					aNewStt.nContent = pEnd->nContent;
				else if( pC )
				{
					aNewStt.nNode = *pC;
					aNewStt.nContent.Assign( pC, pC->Len() );
				}

				if( aNewStt <= *pEnd )
					*pNew->GetPoint() = aNewStt;
			}
			else
				aNewStt = *pNew->GetPoint();
#ifdef DEBUG
            CheckPosition( pNew->GetPoint(), pNew->GetMark() );
#endif
			if( *pNew->GetPoint() != *pNew->GetMark() &&
				_SwRedlineTbl::Insert( pNew, nInsPos ) )
			{
				pNew->CallDisplayFunc();
				bAnyIns = sal_True;
				pNew = 0;
				if( pInsPos && *pInsPos < nInsPos )
					*pInsPos = nInsPos;
			}

			if( aNewStt >= *pEnd ||
				0 == (pC = rNds.GoNext( &aNewStt.nNode )) )
				break;

			aNewStt.nContent.Assign( pC, 0 );

		} while( aNewStt < *pEnd );

	delete pNew;
	delete p, p = 0;
	return bAnyIns;
}

void SwRedlineTbl::Remove( sal_uInt16 nP, sal_uInt16 nL )
{
	SwDoc* pDoc = 0;
	if( !nP && nL && nL == _SwRedlineTbl::Count() )
		pDoc = _SwRedlineTbl::GetObject( 0 )->GetDoc();

	_SwRedlineTbl::Remove( nP, nL );

	ViewShell* pSh;
	if( pDoc && !pDoc->IsInDtor() &&
		0 != ( pSh = pDoc->GetCurrentViewShell()) )	//swmod 071108//swmod 071225
		pSh->InvalidateWindows( SwRect( 0, 0, LONG_MAX, LONG_MAX ) );
}

void SwRedlineTbl::DeleteAndDestroy( sal_uInt16 nP, sal_uInt16 nL )
{
	SwDoc* pDoc = 0;
	if( !nP && nL && nL == _SwRedlineTbl::Count() )
		pDoc = _SwRedlineTbl::GetObject( 0 )->GetDoc();

	_SwRedlineTbl::DeleteAndDestroy( nP, nL );

	ViewShell* pSh;
	if( pDoc && !pDoc->IsInDtor() &&
		0 != ( pSh = pDoc->GetCurrentViewShell() ) )	//swmod 071108//swmod 071225
		pSh->InvalidateWindows( SwRect( 0, 0, LONG_MAX, LONG_MAX ) );
}

// suche den naechsten oder vorherigen Redline mit dergleichen Seq.No
// Mit dem Lookahead kann die Suche eingeschraenkt werden. 0 oder
// USHRT_MAX suchen im gesamten Array.
sal_uInt16 SwRedlineTbl::FindNextOfSeqNo( sal_uInt16 nSttPos, sal_uInt16 nLookahead ) const
{
	return nSttPos + 1 < _SwRedlineTbl::Count()
				? FindNextSeqNo( _SwRedlineTbl::GetObject( nSttPos )
									->GetSeqNo(), nSttPos+1, nLookahead )
				: USHRT_MAX;
}

sal_uInt16 SwRedlineTbl::FindPrevOfSeqNo( sal_uInt16 nSttPos, sal_uInt16 nLookahead ) const
{
	return nSttPos ? FindPrevSeqNo( _SwRedlineTbl::GetObject(
										nSttPos )->GetSeqNo(),
									nSttPos-1, nLookahead )
				   : USHRT_MAX;
}

sal_uInt16 SwRedlineTbl::FindNextSeqNo( sal_uInt16 nSeqNo, sal_uInt16 nSttPos,
									sal_uInt16 nLookahead ) const
{
	sal_uInt16 nRet = USHRT_MAX, nEnd;
	if( nSeqNo && nSttPos < _SwRedlineTbl::Count() )
	{
		nEnd = _SwRedlineTbl::Count();
		if( nLookahead && USHRT_MAX != nLookahead &&
			nSttPos + nLookahead < _SwRedlineTbl::Count() )
			nEnd = nSttPos + nLookahead;

		for( ; nSttPos < nEnd; ++nSttPos )
			if( nSeqNo == _SwRedlineTbl::GetObject( nSttPos )->GetSeqNo() )
			{
				nRet = nSttPos;
				break;
			}
	}
	return nRet;
}

sal_uInt16 SwRedlineTbl::FindPrevSeqNo( sal_uInt16 nSeqNo, sal_uInt16 nSttPos,
									sal_uInt16 nLookahead ) const
{
	sal_uInt16 nRet = USHRT_MAX, nEnd;
	if( nSeqNo && nSttPos < _SwRedlineTbl::Count() )
	{
		nEnd = 0;
		if( nLookahead && USHRT_MAX != nLookahead && nSttPos > nLookahead )
			nEnd = nSttPos - nLookahead;

		++nSttPos;
		while( nSttPos > nEnd )
			if( nSeqNo == _SwRedlineTbl::GetObject( --nSttPos )->GetSeqNo() )
			{
				nRet = nSttPos;
				break;
			}
	}
	return nRet;
}

/* */

SwRedlineExtraData::~SwRedlineExtraData()
{
}

void SwRedlineExtraData::Accept( SwPaM& ) const
{
}

void SwRedlineExtraData::Reject( SwPaM& ) const
{
}

int SwRedlineExtraData::operator == ( const SwRedlineExtraData& ) const
{
	return sal_False;
}


SwRedlineExtraData_FmtColl::SwRedlineExtraData_FmtColl( const String& rColl,
												sal_uInt16 nPoolFmtId,
												const SfxItemSet* pItemSet )
	: sFmtNm(rColl), pSet(0), nPoolId(nPoolFmtId)
{
	if( pItemSet && pItemSet->Count() )
		pSet = new SfxItemSet( *pItemSet );
}

SwRedlineExtraData_FmtColl::~SwRedlineExtraData_FmtColl()
{
	delete pSet;
}

SwRedlineExtraData* SwRedlineExtraData_FmtColl::CreateNew() const
{
	return new SwRedlineExtraData_FmtColl( sFmtNm, nPoolId, pSet );
}

void SwRedlineExtraData_FmtColl::Reject( SwPaM& rPam ) const
{
	SwDoc* pDoc = rPam.GetDoc();

// was ist mit Undo ? ist das abgeschaltet ??
	SwTxtFmtColl* pColl = USHRT_MAX == nPoolId
							? pDoc->FindTxtFmtCollByName( sFmtNm )
							: pDoc->GetTxtCollFromPool( nPoolId );
	if( pColl )
        pDoc->SetTxtFmtColl( rPam, pColl, false );

	if( pSet )
	{
		rPam.SetMark();
		SwPosition& rMark = *rPam.GetMark();
		SwTxtNode* pTNd = rMark.nNode.GetNode().GetTxtNode();
		if( pTNd )
		{
			rMark.nContent.Assign( pTNd, pTNd->GetTxt().Len() );

            if( pTNd->HasSwAttrSet() )
			{
				// nur die setzen, die nicht mehr vorhanden sind. Andere
				// koennen jetzt veraendert drin stehen, aber die werden
				// nicht angefasst.
				SfxItemSet aTmp( *pSet );
				aTmp.Differentiate( *pTNd->GetpSwAttrSet() );
                pDoc->InsertItemSet( rPam, aTmp, 0 );
            }
            else
            {
                pDoc->InsertItemSet( rPam, *pSet, 0 );
            }
        }
		rPam.DeleteMark();
	}
}

int SwRedlineExtraData_FmtColl::operator == ( const SwRedlineExtraData& r) const
{
	const SwRedlineExtraData_FmtColl& rCmp = (SwRedlineExtraData_FmtColl&)r;
	return sFmtNm == rCmp.sFmtNm && nPoolId == rCmp.nPoolId &&
			( ( !pSet && !rCmp.pSet ) ||
			   ( pSet && rCmp.pSet && *pSet == *rCmp.pSet ) );
}

void SwRedlineExtraData_FmtColl::SetItemSet( const SfxItemSet& rSet )
{
	delete pSet;
	if( rSet.Count() )
		pSet = new SfxItemSet( rSet );
	else
		pSet = 0;
}


SwRedlineExtraData_Format::SwRedlineExtraData_Format( const SfxItemSet& rSet )
{
	SfxItemIter aIter( rSet );
	const SfxPoolItem* pItem = aIter.FirstItem();
	while( sal_True )
	{
		aWhichIds.Insert( pItem->Which(), aWhichIds.Count() );
		if( aIter.IsAtEnd() )
			break;
		pItem = aIter.NextItem();
	}
}

SwRedlineExtraData_Format::SwRedlineExtraData_Format(
		const SwRedlineExtraData_Format& rCpy )
	: SwRedlineExtraData(), aWhichIds( (sal_uInt8)rCpy.aWhichIds.Count() )
{
	aWhichIds.Insert( &rCpy.aWhichIds, 0 );
}

SwRedlineExtraData_Format::~SwRedlineExtraData_Format()
{
}


void SwRedlineExtraData_Format::Reject( SwPaM& rPam ) const
{
    SwDoc* pDoc = rPam.GetDoc();

    RedlineMode_t eOld = pDoc->GetRedlineMode();
    pDoc->SetRedlineMode_intern((RedlineMode_t)(eOld & ~(nsRedlineMode_t::REDLINE_ON | nsRedlineMode_t::REDLINE_IGNORE)));

    // eigentlich muesste hier das Attribut zurueck gesetzt werden!!!
    for( sal_uInt16 n = 0, nEnd = aWhichIds.Count(); n < nEnd; ++n )
    {
        pDoc->InsertPoolItem(
            rPam, *GetDfltAttr( aWhichIds[ n ] ), nsSetAttrMode::SETATTR_DONTEXPAND );
    }

    pDoc->SetRedlineMode_intern( eOld );
}

int SwRedlineExtraData_Format::operator == ( const SwRedlineExtraData& rCmp ) const
{
	int nRet = 1;
	sal_uInt16 n = 0, nEnd = aWhichIds.Count();
	if( nEnd != ((SwRedlineExtraData_Format&)rCmp).aWhichIds.Count() )
		nRet = 0;
	else
		for( ; n < nEnd; ++n )
			if( ((SwRedlineExtraData_Format&)rCmp).aWhichIds[n] != aWhichIds[n])
			{
				nRet = 0;
				break;
			}
	return nRet;
}

/* */

SwRedlineData::SwRedlineData( RedlineType_t eT, sal_uInt16 nAut )
	: pNext( 0 ), pExtraData( 0 ), eType( eT ), nAuthor( nAut ), nSeqNo( 0 )
{
	aStamp.SetSec( 0 );
	aStamp.Set100Sec( 0 );
}

SwRedlineData::SwRedlineData(
    const SwRedlineData& rCpy,
    sal_Bool bCpyNext )
    : pNext( ( bCpyNext && rCpy.pNext ) ? new SwRedlineData( *rCpy.pNext ) : 0 )
    , pExtraData( rCpy.pExtraData ? rCpy.pExtraData->CreateNew() : 0 )
    , sComment( rCpy.sComment )
    , aStamp( rCpy.aStamp )
    , eType( rCpy.eType )
    , nAuthor( rCpy.nAuthor )
    , nSeqNo( rCpy.nSeqNo )
{
}

	// fuer sw3io: pNext geht in eigenen Besitz ueber!
SwRedlineData::SwRedlineData(RedlineType_t eT, sal_uInt16 nAut, const DateTime& rDT,
	const String& rCmnt, SwRedlineData *pNxt, SwRedlineExtraData* pData)
	: pNext(pNxt), pExtraData(pData), sComment(rCmnt), aStamp(rDT),
	eType(eT), nAuthor(nAut), nSeqNo(0)
{
}

SwRedlineData::~SwRedlineData()
{
	delete pExtraData;

	if( pData )
		pExtraData = pData->CreateNew();
	else
		pExtraData = 0;
}

// #111827#
String SwRedlineData::GetDescr() const
{
    String aResult;

    aResult += String(SW_RES(STR_REDLINE_INSERT + GetType()));

    return aResult;
}

/* */

SwRedline::SwRedline(RedlineType_t eTyp, const SwPaM& rPam )
	: SwPaM( *rPam.GetMark(), *rPam.GetPoint() ),
	pRedlineData( new SwRedlineData( eTyp, GetDoc()->GetRedlineAuthor() ) ),
	pCntntSect( 0 )
{
	bDelLastPara = bIsLastParaDelete = sal_False;
	bIsVisible = sal_True;
	if( !rPam.HasMark() )
		DeleteMark();
}

SwRedline::SwRedline( const SwRedlineData& rData, const SwPaM& rPam )
	: SwPaM( *rPam.GetMark(), *rPam.GetPoint() ),
	pRedlineData( new SwRedlineData( rData )),
	pCntntSect( 0 )
{
	bDelLastPara = bIsLastParaDelete = sal_False;
	bIsVisible = sal_True;
	if( !rPam.HasMark() )
		DeleteMark();
}

SwRedline::SwRedline( const SwRedlineData& rData, const SwPosition& rPos )
	: SwPaM( rPos ),
	pRedlineData( new SwRedlineData( rData )),
	pCntntSect( 0 )
{
	bDelLastPara = bIsLastParaDelete = sal_False;
	bIsVisible = sal_True;
}

SwRedline::SwRedline( const SwRedline& rCpy )
	: SwPaM( *rCpy.GetMark(), *rCpy.GetPoint() ),
	pRedlineData( new SwRedlineData( *rCpy.pRedlineData )),
	pCntntSect( 0 )
{
	bDelLastPara = bIsLastParaDelete = sal_False;
	bIsVisible = sal_True;
	if( !rCpy.HasMark() )
		DeleteMark();
}

SwRedline::~SwRedline()
{
	if( pCntntSect )
	{
		// dann den Content Bereich loeschen
		if( !GetDoc()->IsInDtor() )
			GetDoc()->DeleteSection( &pCntntSect->GetNode() );
		delete pCntntSect;
	}
	delete pRedlineData;
}

// liegt eine gueltige Selektion vor?
sal_Bool SwRedline::HasValidRange() const
{
	const SwNode* pPtNd = &GetPoint()->nNode.GetNode(),
				* pMkNd = &GetMark()->nNode.GetNode();
    if( pPtNd->StartOfSectionNode() == pMkNd->StartOfSectionNode() &&
        !pPtNd->StartOfSectionNode()->IsTableNode() &&
		// JP 18.5.2001: Bug 87222 - invalid if points on the end of content
        // DVO 25.03.2002: #96530# end-of-content only invalid if no content
        //                 index exists
		( pPtNd != pMkNd || GetContentIdx() != NULL ||
          pPtNd != &pPtNd->GetNodes().GetEndOfContent() )
		)
		return sal_True;
	return sal_False;
}

void SwRedline::CallDisplayFunc( sal_uInt16 nLoop )
{
	switch( nsRedlineMode_t::REDLINE_SHOW_MASK & GetDoc()->GetRedlineMode() )
	{
	case nsRedlineMode_t::REDLINE_SHOW_INSERT | nsRedlineMode_t::REDLINE_SHOW_DELETE:
		Show( nLoop );
		break;
	case nsRedlineMode_t::REDLINE_SHOW_INSERT:
		Hide( nLoop );
		break;
	case nsRedlineMode_t::REDLINE_SHOW_DELETE:
		ShowOriginal( nLoop );
		break;
	}
}

void SwRedline::Show( sal_uInt16 nLoop )
{
	if( 1 <= nLoop )
	{
		SwDoc* pDoc = GetDoc();
		RedlineMode_t eOld = pDoc->GetRedlineMode();
		pDoc->SetRedlineMode_intern((RedlineMode_t)(eOld | nsRedlineMode_t::REDLINE_IGNORE));
        ::sw::UndoGuard const undoGuard(pDoc->GetIDocumentUndoRedo());

		switch( GetType() )
		{
		case nsRedlineType_t::REDLINE_INSERT: 			// Inhalt wurde eingefuegt
			bIsVisible = sal_True;
			MoveFromSection();
			break;

		case nsRedlineType_t::REDLINE_DELETE: 			// Inhalt wurde geloescht
			bIsVisible = sal_True;
			MoveFromSection();
			break;

		case nsRedlineType_t::REDLINE_FORMAT:			// Attributierung wurde angewendet
		case nsRedlineType_t::REDLINE_TABLE:				// TabellenStruktur wurde veraendert
			InvalidateRange();
			break;
		default:
			break;
		}
		pDoc->SetRedlineMode_intern( eOld );
    }
}

void SwRedline::Hide( sal_uInt16 nLoop )
{
	SwDoc* pDoc = GetDoc();
	RedlineMode_t eOld = pDoc->GetRedlineMode();
	pDoc->SetRedlineMode_intern((RedlineMode_t)(eOld | nsRedlineMode_t::REDLINE_IGNORE));
    ::sw::UndoGuard const undoGuard(pDoc->GetIDocumentUndoRedo());

	switch( GetType() )
	{
	case nsRedlineType_t::REDLINE_INSERT: 			// Inhalt wurde eingefuegt
		bIsVisible = sal_True;
		if( 1 <= nLoop )
			MoveFromSection();
		break;

	case nsRedlineType_t::REDLINE_DELETE: 			// Inhalt wurde geloescht
		bIsVisible = sal_False;
		switch( nLoop )
		{
		case 0:	MoveToSection();	break;
		case 1:	CopyToSection();	break;
		case 2:	DelCopyOfSection();	break;
		}
		break;

	case nsRedlineType_t::REDLINE_FORMAT:			// Attributierung wurde angewendet
	case nsRedlineType_t::REDLINE_TABLE:				// TabellenStruktur wurde veraendert
		if( 1 <= nLoop )
			InvalidateRange();
		break;
	default:
		break;
	}
	pDoc->SetRedlineMode_intern( eOld );
}

void SwRedline::ShowOriginal( sal_uInt16 nLoop )
{
	SwDoc* pDoc = GetDoc();
	RedlineMode_t eOld = pDoc->GetRedlineMode();
	SwRedlineData* pCur;

	pDoc->SetRedlineMode_intern((RedlineMode_t)(eOld | nsRedlineMode_t::REDLINE_IGNORE));
    ::sw::UndoGuard const undoGuard(pDoc->GetIDocumentUndoRedo());

	// bestimme den Type, ist der erste auf Stack
	for( pCur = pRedlineData; pCur->pNext; )
		pCur = pCur->pNext;

	switch( pCur->eType )
	{
	case nsRedlineType_t::REDLINE_INSERT: 			// Inhalt wurde eingefuegt
		bIsVisible = sal_False;
		switch( nLoop )
		{
		case 0:	MoveToSection();	break;
		case 1:	CopyToSection();	break;
		case 2:	DelCopyOfSection();	break;
		}
		break;

	case nsRedlineType_t::REDLINE_DELETE: 			// Inhalt wurde geloescht
		bIsVisible = sal_True;
		if( 1 <= nLoop )
			MoveFromSection();
		break;

	case nsRedlineType_t::REDLINE_FORMAT:			// Attributierung wurde angewendet
	case nsRedlineType_t::REDLINE_TABLE:				// TabellenStruktur wurde veraendert
		if( 1 <= nLoop )
			InvalidateRange();
		break;
	default:
		break;
	}
	pDoc->SetRedlineMode_intern( eOld );
}


void SwRedline::InvalidateRange()		// das Layout anstossen
{
	sal_uLong nSttNd = GetMark()->nNode.GetIndex(),
			nEndNd = GetPoint()->nNode.GetIndex();
	sal_uInt16 nSttCnt = GetMark()->nContent.GetIndex(),
			nEndCnt = GetPoint()->nContent.GetIndex();

	if( nSttNd > nEndNd || ( nSttNd == nEndNd && nSttCnt > nEndCnt ))
	{
		sal_uLong nTmp = nSttNd; nSttNd = nEndNd; nEndNd = nTmp;
		nTmp = nSttCnt; nSttCnt = nEndCnt; nEndCnt = (sal_uInt16)nTmp;
	}

    SwNodes& rNds = GetDoc()->GetNodes();

    for(sal_uLong n(nSttNd); n <= nEndNd; ++n)
    {
        SwNode* pNode = rNds[n];

        if(pNode && ND_TEXTNODE == pNode->GetNodeType())
        {
            SwTxtNode* pNd = static_cast< SwTxtNode* >(pNode);
            SwUpdateAttr aHt(
                n == nSttNd ? nSttCnt : 0,
                n == nEndNd ? nEndCnt : pNd->GetTxt().Len(),
                RES_FMT_CHG);

            pNd->ModifyNotification(&aHt, &aHt);
        }
    }
}

/*************************************************************************
 *                      SwRedline::CalcStartEnd()
 * Calculates the start and end position of the intersection rTmp and
 * text node nNdIdx
 *************************************************************************/

void SwRedline::CalcStartEnd( sal_uLong nNdIdx, sal_uInt16& nStart, sal_uInt16& nEnd ) const
{
    const SwPosition *pRStt = Start(), *pREnd = End();
	if( pRStt->nNode < nNdIdx )
	{
		if( pREnd->nNode > nNdIdx )
		{
			nStart = 0;				// Absatz ist komplett enthalten
			nEnd = STRING_LEN;
		}
		else
		{
			ASSERT( pREnd->nNode == nNdIdx,
				"SwRedlineItr::Seek: GetRedlinePos Error" );
			nStart = 0;				// Absatz wird vorne ueberlappt
			nEnd = pREnd->nContent.GetIndex();
		}
	}
	else if( pRStt->nNode == nNdIdx )
	{
		nStart = pRStt->nContent.GetIndex();
		if( pREnd->nNode == nNdIdx )
			nEnd = pREnd->nContent.GetIndex(); // Innerhalb des Absatzes
		else
			nEnd = STRING_LEN;		// Absatz wird hinten ueberlappt
	}
	else
	{
		nStart = STRING_LEN;
		nEnd = STRING_LEN;
	}
}

void SwRedline::MoveToSection()
{
	if( !pCntntSect )
	{
		const SwPosition* pStt = Start(),
						* pEnd = pStt == GetPoint() ? GetMark() : GetPoint();

		SwDoc* pDoc = GetDoc();
		SwPaM aPam( *pStt, *pEnd );
		SwCntntNode* pCSttNd = pStt->nNode.GetNode().GetCntntNode();
		SwCntntNode* pCEndNd = pEnd->nNode.GetNode().GetCntntNode();

		if( !pCSttNd )
		{
			// damit die Indizies der anderen Redlines nicht mitverschoben
			// werden, diese aufs Ende setzen (ist exclusive).
			const SwRedlineTbl& rTbl = pDoc->GetRedlineTbl();
			for( sal_uInt16 n = 0; n < rTbl.Count(); ++n )
			{
				SwRedline* pRedl = rTbl[ n ];
			SwTxtFmtColl* pColl = (pCSttNd && pCSttNd->IsTxtNode() )
									? ((SwTxtNode*)pCSttNd)->GetTxtColl()
									: (pCEndNd && pCEndNd->IsTxtNode() )
										? ((SwTxtNode*)pCEndNd)->GetTxtColl()
										: pDoc->GetTxtCollFromPool(
												RES_POOLCOLL_STANDARD );

			pSttNd = rNds.MakeTextSection( SwNodeIndex( rNds.GetEndOfRedlines() ),
											SwNormalStartNode, pColl );
			SwTxtNode* pTxtNd = rNds[ pSttNd->GetIndex() + 1 ]->GetTxtNode();

			SwNodeIndex aNdIdx( *pTxtNd );
			SwPosition aPos( aNdIdx, SwIndex( pTxtNd ));
			if( pCSttNd && pCEndNd )
				pDoc->MoveAndJoin( aPam, aPos, IDocumentContentOperations::DOC_MOVEDEFAULT );
			else
			{
				if( pCSttNd && !pCEndNd )
					bDelLastPara = sal_True;
                pDoc->MoveRange( aPam, aPos,
                    IDocumentContentOperations::DOC_MOVEDEFAULT );
			}
		}
		else
		{
			pSttNd = rNds.MakeEmptySection( SwNodeIndex( rNds.GetEndOfRedlines() ),
											SwNormalStartNode );

			SwPosition aPos( *pSttNd->EndOfSectionNode() );
            pDoc->MoveRange( aPam, aPos,
                IDocumentContentOperations::DOC_MOVEDEFAULT );
		}
		pCntntSect = new SwNodeIndex( *pSttNd );

		if( pStt == GetPoint() )
			Exchange();

		DeleteMark();
	}
	else
		InvalidateRange();
}

void SwRedline::CopyToSection()
{
	if( !pCntntSect )
	{
		const SwPosition* pStt = Start(),
						* pEnd = pStt == GetPoint() ? GetMark() : GetPoint();

		SwCntntNode* pCSttNd = pStt->nNode.GetNode().GetCntntNode();
		SwCntntNode* pCEndNd = pEnd->nNode.GetNode().GetCntntNode();

		SwStartNode* pSttNd;
		SwDoc* pDoc = GetDoc();
		SwNodes& rNds = pDoc->GetNodes();

		sal_Bool bSaveCopyFlag = pDoc->IsCopyIsMove(),
			 bSaveRdlMoveFlg = pDoc->IsRedlineMove();
		pDoc->SetCopyIsMove( sal_True );

        // #100619# The IsRedlineMove() flag causes the behaviour of the
        // SwDoc::_CopyFlyInFly method to change, which will eventually be
        // called by the pDoc->Copy line below (through SwDoc::_Copy,
        // SwDoc::CopyWithFlyInFly). This rather obscure bugfix was introduced
        // for #63198# and #64896#, and apparently never really worked.
		pDoc->SetRedlineMove( pStt->nContent == 0 );

		if( pCSttNd )
		{
			SwTxtFmtColl* pColl = (pCSttNd && pCSttNd->IsTxtNode() )
									? ((SwTxtNode*)pCSttNd)->GetTxtColl()
									: pDoc->GetTxtCollFromPool(
												RES_POOLCOLL_STANDARD );

			pSttNd = rNds.MakeTextSection( SwNodeIndex( rNds.GetEndOfRedlines() ),
											SwNormalStartNode, pColl );

			SwNodeIndex aNdIdx( *pSttNd, 1 );
			SwTxtNode* pTxtNd = aNdIdx.GetNode().GetTxtNode();
			SwPosition aPos( aNdIdx, SwIndex( pTxtNd ));
            pDoc->CopyRange( *this, aPos, false );

			// JP 08.10.98: die Vorlage vom EndNode ggfs. mit uebernehmen
			//				- ist im Doc::Copy nicht erwuenscht
			if( pCEndNd && pCEndNd != pCSttNd )
			{
				SwCntntNode* pDestNd = aPos.nNode.GetNode().GetCntntNode();
				if( pDestNd )
				{
					if( pDestNd->IsTxtNode() && pCEndNd->IsTxtNode() )
						((SwTxtNode*)pCEndNd)->CopyCollFmt(
											*(SwTxtNode*)pDestNd );
					else
						pDestNd->ChgFmtColl( pCEndNd->GetFmtColl() );
				}
			}
		}
		else
		{
			pSttNd = rNds.MakeEmptySection( SwNodeIndex( rNds.GetEndOfRedlines() ),
											SwNormalStartNode );

			if( pCEndNd )
			{
				SwPosition aPos( *pSttNd->EndOfSectionNode() );
                pDoc->CopyRange( *this, aPos, false );
			}
			else
			{
				SwNodeIndex aInsPos( *pSttNd->EndOfSectionNode() );
				SwNodeRange aRg( pStt->nNode, 0, pEnd->nNode, 1 );
                pDoc->CopyWithFlyInFly( aRg, 0, aInsPos );
			}
		}
		pCntntSect = new SwNodeIndex( *pSttNd );

		pDoc->SetCopyIsMove( bSaveCopyFlag );
		pDoc->SetRedlineMove( bSaveRdlMoveFlg );
	}
}

void SwRedline::DelCopyOfSection()
{
	if( pCntntSect )
	{
		const SwPosition* pStt = Start(),
						* pEnd = pStt == GetPoint() ? GetMark() : GetPoint();

		SwDoc* pDoc = GetDoc();
		SwPaM aPam( *pStt, *pEnd );
		SwCntntNode* pCSttNd = pStt->nNode.GetNode().GetCntntNode();
		SwCntntNode* pCEndNd = pEnd->nNode.GetNode().GetCntntNode();

		if( !pCSttNd )
		{
			// damit die Indizies der anderen Redlines nicht mitverschoben
			// werden, diese aufs Ende setzen (ist exclusive).
			const SwRedlineTbl& rTbl = pDoc->GetRedlineTbl();
			for( sal_uInt16 n = 0; n < rTbl.Count(); ++n )
			{
				SwRedline* pRedl = rTbl[ n ];
				if( pRedl->GetBound(sal_True) == *pStt )
					pRedl->GetBound(sal_True) = *pEnd;
				if( pRedl->GetBound(sal_False) == *pStt )
					pRedl->GetBound(sal_False) = *pEnd;
			}
		}

		else if( pCSttNd || pCEndNd )
		{
			if( pCSttNd && !pCEndNd )
				bDelLastPara = sal_True;
            pDoc->DeleteRange( aPam );

			if( bDelLastPara )
			{
                // #100611# To prevent dangling references to the paragraph to
                // be deleted, redline that point into this paragraph should be
                // moved to the new end position. Since redlines in the redline
                // table are sorted and the pEnd position is an endnode (see
                // bDelLastPara condition above), only redlines before the
                // current ones can be affected.
				const SwRedlineTbl& rTbl = pDoc->GetRedlineTbl();
				sal_uInt16 n = rTbl.GetPos( this );
                ASSERT( n != USHRT_MAX, "How strange. We don't exist!" );
				for( sal_Bool bBreak = sal_False; !bBreak && n > 0; )
				{
                    --n;
					bBreak = sal_True;
					if( rTbl[ n ]->GetBound(sal_True) == *aPam.GetPoint() )
					{
						rTbl[ n ]->GetBound(sal_True) = *pEnd;
						bBreak = sal_False;
					}
					if( rTbl[ n ]->GetBound(sal_False) == *aPam.GetPoint() )
					{
						rTbl[ n ]->GetBound(sal_False) = *pEnd;
						bBreak = sal_False;
					}
				}

				SwPosition aEnd( *pEnd );
				*GetPoint() = *pEnd;
				*GetMark() = *pEnd;
				DeleteMark();

				aPam.GetBound( sal_True ).nContent.Assign( 0, 0 );
				aPam.GetBound( sal_False ).nContent.Assign( 0, 0 );
				aPam.DeleteMark();
				pDoc->DelFullPara( aPam );
			}
		}
		else
        {
            pDoc->DeleteRange( aPam );
        }

		if( pStt == GetPoint() )
			Exchange();

		DeleteMark();
	}
}

void SwRedline::MoveFromSection()
{
	if( pCntntSect )
	{
		SwDoc* pDoc = GetDoc();
		const SwRedlineTbl& rTbl = pDoc->GetRedlineTbl();
		SvPtrarr aBeforeArr( 16, 16 ), aBehindArr( 16, 16 );
		sal_uInt16 nMyPos = rTbl.GetPos( this );
		ASSERT( this, "this nicht im Array?" );
		for( bBreak = sal_False, n = nMyPos; !bBreak && n ; )
		{
			--n;
			bBreak = sal_True;
			if( rTbl[ n ]->GetBound(sal_True) == *GetPoint() )
			{
				void* pTmp = &rTbl[ n ]->GetBound(sal_True);
				aBeforeArr.Insert( pTmp, aBeforeArr.Count() );
				bBreak = sal_False;
			}
			if( rTbl[ n ]->GetBound(sal_False) == *GetPoint() )
			{
				void* pTmp = &rTbl[ n ]->GetBound(sal_False);
				aBeforeArr.Insert( pTmp, aBeforeArr.Count() );
				bBreak = sal_False;
			}
		}

        // --> OD 2009-03-17 #i95711#
        const SwNode* pKeptCntntSectNode( &pCntntSect->GetNode() );
        // <--
		{
			SwPaM aPam( pCntntSect->GetNode(),
						*pCntntSect->GetNode().EndOfSectionNode(), 1,
						( bDelLastPara ? -2 : -1 ) );
			SwCntntNode* pCNd = aPam.GetCntntNode();
			if( pCNd )
				aPam.GetPoint()->nContent.Assign( pCNd, pCNd->Len() );
			else
				aPam.GetPoint()->nNode++;

			SwFmtColl* pColl = pCNd && pCNd->Len() && aPam.GetPoint()->nNode !=
										aPam.GetMark()->nNode
								? pCNd->GetFmtColl() : 0;

			SwNodeIndex aNdIdx( GetPoint()->nNode, -1 );
			sal_uInt16 nPos = GetPoint()->nContent.GetIndex();

			SwPosition aPos( *GetPoint() );
			if( bDelLastPara && *aPam.GetPoint() == *aPam.GetMark() )
			{
				aPos.nNode--;

				pDoc->AppendTxtNode( aPos );
            }
            else
            {
                pDoc->MoveRange( aPam, aPos,
                    IDocumentContentOperations::DOC_MOVEALLFLYS );
            }

			SetMark();
			*GetPoint() = aPos;
			GetMark()->nNode = aNdIdx.GetIndex() + 1;
			pCNd = GetMark()->nNode.GetNode().GetCntntNode();
			GetMark()->nContent.Assign( pCNd, nPos );

			if( bDelLastPara )
			{
				GetPoint()->nNode++;
				GetPoint()->nContent.Assign( pCNd = GetCntntNode(), 0 );
				bDelLastPara = sal_False;
			}
			else if( pColl )
				pCNd = GetCntntNode();

			if( pColl && pCNd )
				pCNd->ChgFmtColl( pColl );
		}
        // --> OD 2009-03-17 #i95771#
        // Under certain conditions the previous <SwDoc::Move(..)> has already
        // remove the change tracking section of this <SwRedline> instance from
        // the change tracking nodes area.
        // Thus, check, if <pCntntSect> still points to the change tracking section
        // by comparing it with the "indexed" <SwNode> instance copied before
        // perform the intrinsic move.
        // Note: Such condition is e.g. a "delete" change tracking only containing a table.
        if ( &pCntntSect->GetNode() == pKeptCntntSectNode )
        {
            pDoc->DeleteSection( &pCntntSect->GetNode() );
        }
        // <--
		delete pCntntSect, pCntntSect = 0;

        // #100611# adjustment of redline table positions must take start and
        // end into account, not point and mark.
		for( n = 0; n < aBeforeArr.Count(); ++n )
			*(SwPosition*)aBeforeArr[ n ] = *Start();
		for( n = 0; n < aBehindArr.Count(); ++n )
			*(SwPosition*)aBehindArr[ n ] = *End();
	}
	else
		InvalidateRange();
}

// fuers Undo
void SwRedline::SetContentIdx( const SwNodeIndex* pIdx )
{
	if( pIdx && !pCntntSect )
	{
		pCntntSect = new SwNodeIndex( *pIdx );
		bIsVisible = sal_False;
	}
	else if( !pIdx && pCntntSect )
	{
		delete pCntntSect, pCntntSect = 0;
		bIsVisible = sal_False;
	}
#ifdef DBG_UTIL
	else
		ASSERT( sal_False, "this is not a valid operation" );
#endif
}

sal_Bool SwRedline::CanCombine( const SwRedline& rRedl ) const
{
	return	IsVisible() && rRedl.IsVisible() &&
			pRedlineData->CanCombine( *rRedl.pRedlineData );
}

void SwRedline::PushData( const SwRedline& rRedl, sal_Bool bOwnAsNext )
{
//	SwRedlineData* pNew = new SwRedlineData( rRedl.GetType(),
//											 rRedl.GetAuthor() );
	SwRedlineData* pNew = new SwRedlineData( *rRedl.pRedlineData, sal_False );
	if( bOwnAsNext )
	{
		pNew->pNext = pRedlineData;
		pRedlineData = pNew;
	}
	else
	{
		pNew->pNext = pRedlineData->pNext;
		pRedlineData->pNext = pNew;
	}
}

sal_Bool SwRedline::PopData()
{
	if( !pRedlineData->pNext )
		return sal_False;
	SwRedlineData* pCur = pRedlineData;
	pRedlineData = pCur->pNext;
	pCur->pNext = 0;
	delete pCur;
	return sal_True;
}

sal_uInt16 SwRedline::GetStackCount() const
{
	sal_uInt16 nRet = 1;
	for( SwRedlineData* pCur = pRedlineData; pCur->pNext; ++nRet )
		pCur = pCur->pNext;
	return nRet;
}

// -> #111827#
sal_uInt16 SwRedline::GetAuthor( sal_uInt16 nPos ) const
{
    return GetRedlineData(nPos).nAuthor;
}


const DateTime& SwRedline::GetTimeStamp( sal_uInt16 nPos ) const
{
    return GetRedlineData(nPos).aStamp;
}


const String& SwRedline::GetComment( sal_uInt16 nPos ) const
{
    return GetRedlineData(nPos).sComment;
}
// <- #111827#

int SwRedline::operator==( const SwRedline& rCmp ) const
{
	return this == &rCmp;
}

int SwRedline::operator<( const SwRedline& rCmp ) const
{
    sal_Bool nResult = sal_False;

    if (*Start() < *rCmp.Start())
        nResult = sal_True;
    else if (*Start() == *rCmp.Start())
        if (*End() < *rCmp.End())
            nResult = sal_True;

    return nResult;
}


String SwRedline::GetDescr(sal_uInt16 nPos)
{
    String aResult;

    // get description of redline data (e.g.: "insert $1")
    aResult = GetRedlineData(nPos).GetDescr();

    SwPaM * pPaM = NULL;
    bool bDeletePaM = false;

    else // otherwise it is saved in pCntntSect
    {
        SwNodeIndex aTmpIdx( *pCntntSect->GetNode().EndOfSectionNode() );
        pPaM = new SwPaM(*pCntntSect, aTmpIdx );
        bDeletePaM = true;
    }

    // replace $1 in description by description of the redlines text
    String aTmpStr;
    aTmpStr += String(SW_RES(STR_START_QUOTE));
    aTmpStr += ShortenString(pPaM->GetTxt(), nUndoStringLength,
                             String(SW_RES(STR_LDOTS)));
    aTmpStr += String(SW_RES(STR_END_QUOTE));

    SwRewriter aRewriter;
    aRewriter.AddRule(UNDO_ARG1, aTmpStr);

    aResult = aRewriter.Apply(aResult);

    if (bDeletePaM)
        delete pPaM;

    return aResult;
}
// <- #111827#


bool SwDoc::IsInRedlines(const SwNode & rNode) const
{
    SwPosition aPos(rNode);
    SwNode & rEndOfRedlines = GetNodes().GetEndOfRedlines();
    SwPaM aPam(SwPosition(*rEndOfRedlines.StartOfSectionNode()),
               SwPosition(rEndOfRedlines));

    return aPam.ContainsPosition(aPos) ? true : false;
}
