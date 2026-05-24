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

#include <com/sun/star/embed/EmbedMisc.hpp>
#include "hintids.hxx"
#include <svx/sdrobjectfilter.hxx>
#include <svx/svditer.hxx>
#include <svx/svdobj.hxx>
#include <svx/svdouno.hxx>
#include <svx/svdoole2.hxx>
#include <svx/svdogrp.hxx>
#include <svx/svdocirc.hxx>
#include <svx/svdopath.hxx>
#include <svx/sxciaitm.hxx>
#include <svx/xfillit.hxx>
#include <svx/svdocapt.hxx>
#include <sfx2/app.hxx>
#include <editeng/boxitem.hxx>
#include <editeng/opaqitem.hxx>
#include <editeng/protitem.hxx>
#include <svx/svdpage.hxx>
#include <svx/svdpagv.hxx>
#include <IDocumentSettingAccess.hxx>
#include <cmdid.h>
#include <poolfmt.hrc>      // fuer InitFldTypes
#include <frmfmt.hxx>
#include <frmatr.hxx>
#include <fmtfsize.hxx>
#include <fmtanchr.hxx>
#include <fmtornt.hxx>
#include <fmtsrnd.hxx>
#include <fmtcntnt.hxx>
#include <fmtflcnt.hxx>
#include <fmtcnct.hxx>
#include <docary.hxx>
#include <tblsel.hxx>
#include <swtable.hxx>
#include <flyfrms.hxx>
#include "fesh.hxx"
#include "rootfrm.hxx"
#include "pagefrm.hxx"
#include "sectfrm.hxx"
#include "doc.hxx"
#include <IDocumentUndoRedo.hxx>
#include "dview.hxx"
#include "dflyobj.hxx"
#include "dcontact.hxx"
#include "viewimp.hxx"
#include "flyfrm.hxx"
#include "pam.hxx"
#include "ndole.hxx"
#include "ndgrf.hxx"
#include "ndtxt.hxx"
#include "viewopt.hxx"					// fuer GetHTMLMode
#include "swundo.hxx"
#include "notxtfrm.hxx"
#include "txtfrm.hxx"
#include "txatbase.hxx"
#include "mdiexp.hxx"					// fuer Update der Statuszeile bei drag
#include <sortedobjs.hxx>
#include <HandleAnchorNodeChg.hxx>
#include <basegfx/polygon/b2dpolygon.hxx>
#include <switerator.hxx>
#include <drawdoc.hxx>

#define SCROLLVAL 75

using namespace com::sun::star;

//Tattergrenze fuer Drawing-SS
#define MINMOVE ((sal_uInt16)GetOut()->PixelToLogic(Size(Imp()->GetDrawView()->GetMarkHdlSizePixel()/2,0)).Width())

SwFlyFrm *GetFlyFromMarked( const SdrMarkList *pLst, ViewShell *pSh )
{
	if ( !pLst )
		pLst = pSh->HasDrawView() ? &pSh->Imp()->GetDrawView()->GetMarkedObjectList():0;

	if ( pLst && pLst->GetMarkCount() == 1 )
	{
		SdrObject *pO = pLst->GetMark( 0 )->GetMarkedSdrObj();
		if ( pO && pO->ISA(SwVirtFlyDrawObj) )
			return ((SwVirtFlyDrawObj*)pO)->GetFlyFrm();
	}
	return 0;
}


/*************************************************************************
|*
|*	SwFEShell::GetSelFrmType()
|*
*************************************************************************/


sal_uInt16 SwFEShell::GetSelFrmType() const
{
    sal_uInt16 eType;

    // get marked frame list, and check if anything is selected
    const SdrMarkList* pMarkList = _GetMarkList();
    if( pMarkList == NULL  ||  pMarkList->GetMarkCount() == 0 )
        eType = FRMTYPE_NONE;
    else
    {
        // obtain marked item as fly frame; if no fly frame, it must
        // be a draw object
        const SwFlyFrm* pFly = ::GetFlyFromMarked(pMarkList, (ViewShell*)this);
        if ( pFly != NULL )
        {
            if( pFly->IsFlyLayFrm() )
                eType = FRMTYPE_FLY_FREE;
            else if( pFly->IsFlyAtCntFrm() )
                eType = FRMTYPE_FLY_ATCNT;
            else
            {
                ASSERT( pFly->IsFlyInCntFrm(), "Neuer Rahmentyp?" );
                eType = FRMTYPE_FLY_INCNT;
            }
    bool bRet = false;

    // basically, copy the mechanism from GetSelFrmType(), but call
    // CheckControl... if you get a drawing object
    const SdrMarkList* pMarkList = _GetMarkList();
    if( pMarkList != NULL  &&  pMarkList->GetMarkCount() == 1 )
    {
        // if we have one marked object, get the SdrObject and check
        // whether it contains a control
        const SdrObject* pSdrObject = pMarkList->GetMark( 0 )->GetMarkedSdrObj();
        bRet = pSdrObject && ::CheckControlLayer( pSdrObject );
    }
    return bRet;
}

/*************************************************************************
|*
|*	SwFEShell::Scroll()
|*
*************************************************************************/

void SwFEShell::ScrollTo( const Point &rPt )
{
	const SwRect aRect( rPt, rPt );
	if ( IsScrollMDI( this, aRect ) &&
		 (!Imp()->GetDrawView()->GetMarkedObjectList().GetMarkCount() ||
		  Imp()->IsDragPossible( rPt )) )
	{
		//SwSaveHdl aSave( Imp() );
		ScrollMDI( this, aRect, SCROLLVAL, SCROLLVAL );
	}
}

/*************************************************************************
|*
|*	SwFEShell::SetDragMode()
|*
*************************************************************************/

void SwFEShell::SetDragMode( sal_uInt16 eDragMode )
{
	if ( Imp()->HasDrawView() )
		Imp()->GetDrawView()->SetDragMode( (SdrDragMode)eDragMode );
}

/*************************************************************************
|*
|*	SwFEShell::BeginDrag()
|*
*************************************************************************/

long SwFEShell::BeginDrag( const Point* pPt, sal_Bool )
{
	SdrView *pView = Imp()->GetDrawView();
	if ( pView && pView->AreObjectsMarked() )
	{
		delete pChainFrom; delete pChainTo; pChainFrom = pChainTo = 0;
		SdrHdl* pHdl = pView->PickHandle( *pPt );
		pView->BegDragObj( *pPt, 0 /*GetWin()*/, pHdl );
		::FrameNotify( this, FLY_DRAG );
		return 1;
	}
	return 0;
}
/*************************************************************************
|*
|*	SwFEShell::Drag()
|*
*************************************************************************/

long SwFEShell::Drag( const Point *pPt, sal_Bool )
{
	ASSERT( Imp()->HasDrawView(), "Drag without DrawView?" );
	if ( Imp()->GetDrawView()->IsDragObj() )
	{
		ScrollTo( *pPt );
		Imp()->GetDrawView()->MovDragObj( *pPt );
		Imp()->GetDrawView()->ShowDragAnchor();
		::FrameNotify( this, FLY_DRAG );
		return 1;
	}
	return 0;
}

/*************************************************************************
|*
|*	SwFEShell::EndDrag()
|*
*************************************************************************/

long SwFEShell::EndDrag( const Point *, sal_Bool )
{
	ASSERT( Imp()->HasDrawView(), "EndDrag without DrawView?" );
	SdrView *pView = Imp()->GetDrawView();
	if ( pView->IsDragObj() )
	{
		//Start-/EndActions nur an der ViewShell aufsetzen
		ViewShell *pSh = this;
		do {
			pSh->StartAction();
		} while ( this != (pSh = (ViewShell*)pSh->GetNext()) );

		StartUndo( UNDO_START );

		//#50778# Bug im Draging: Im StartAction wird ein HideShowXor gerufen.
		//Im EndDragObj() wird dies unsinniger und faelschlicherweise wieder
		//Rueckgaengig gemacht. Um Konsistenz herzustellen muessen wir das
		//Xor also wieder zur Anzeige bringen.

        // Reanimation from the hack #50778 to fix bug #97057
        // May be not the best solution, but the one with lowest risc at the moment.
        //pView->ShowShownXor( GetOut() );

		pView->EndDragObj();
		// DrawUndo-Action auf FlyFrames werden nicht gespeichert
		//				Die Fly aendern das Flag
        GetDoc()->GetIDocumentUndoRedo().DoDrawUndo(true);
		ChgAnchor( 0, sal_True );

		EndUndo( UNDO_END );


		GetDoc()->SetModified();
		::FrameNotify( this, FLY_DRAG );
		return 1;
	}
	return 0;
}

/*************************************************************************
|*
|*	SwFEShell::BreakDrag()
|*
*************************************************************************/

void SwFEShell::BreakDrag()
{
	ASSERT( Imp()->HasDrawView(), "BreakDrag without DrawView?" );
	if ( Imp()->GetDrawView()->IsDragObj() )
		Imp()->GetDrawView()->BrkDragObj();
	SetChainMarker();
}

/*************************************************************************
|*
|*	SwFEShell::SelFlyGrabCrsr()
|*
|* 	Beschreibung		Wenn ein Fly selektiert ist, zieht er den Crsr in
|* 						den ersten CntntFrm
*************************************************************************/

const SwFrmFmt* SwFEShell::SelFlyGrabCrsr()
{
	if ( Imp()->HasDrawView() )
	{
		const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
		SwFlyFrm *pFly = ::GetFlyFromMarked( &rMrkList, this );

		if( pFly )
		{
			SwCntntFrm *pCFrm = pFly->ContainsCntnt();
			if ( pCFrm )
			{
				SwCntntNode	*pCNode = pCFrm->GetNode();
                // --> OD 2007-07-25 #126039#
                // assure, that the cursor is consistent.
                KillPams();
                ClearMark();
                // <--
				SwPaM		*pCrsr	= GetCrsr();

				pCrsr->GetPoint()->nNode = *pCNode;
				pCrsr->GetPoint()->nContent.Assign( pCNode, 0 );

				SwRect& rChrRect = (SwRect&)GetCharRect();
				rChrRect = pFly->Prt();
				rChrRect.Pos() += pFly->Frm().Pos();
				GetCrsrDocPos() = rChrRect.Pos();
			}
			return pFly->GetFmt();
		}
	}
	return 0;
}


/*************************************************************************
|*
|*	SwFEShell::SelectionToTop(), SelectionToBottom()
|*
|* 	Beschreibung		Selektion nach oben/unten (Z-Order)
|*
*************************************************************************/


void SwFEShell::SelectionToTop( sal_Bool bTop )
{
	ASSERT( Imp()->HasDrawView(), "SelectionToTop without DrawView?" );
	const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
	ASSERT( rMrkList.GetMarkCount(), "Kein Object Selektiert." );

	SwFlyFrm *pFly = ::GetFlyFromMarked( &rMrkList, this );
	if ( pFly && pFly->IsFlyInCntFrm() )
		return;

	StartAllAction();
	if ( bTop )
		Imp()->GetDrawView()->PutMarkedToTop();
	else
		Imp()->GetDrawView()->MovMarkedToTop();
	::lcl_NotifyNeighbours( &rMrkList );
	GetDoc()->SetModified();
	EndAllAction();
}

void SwFEShell::SelectionToBottom( sal_Bool bBottom )
{
	ASSERT( Imp()->HasDrawView(), "SelectionToBottom without DrawView?" );
	const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
	ASSERT( rMrkList.GetMarkCount(), "Kein Object Selektiert." );

	SwFlyFrm *pFly = ::GetFlyFromMarked( &rMrkList, this );
	if ( pFly && pFly->IsFlyInCntFrm() )
		return;

	StartAllAction();
	short nRet = SHRT_MAX;
	if ( Imp()->HasDrawView() )
	{
		const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
		for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
		{
			const SdrObject *pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
            if( !pObj )
                continue;
			if ( nRet == SHRT_MAX )
				nRet = pObj->GetLayer();
			else if ( nRet != pObj->GetLayer() )
			{
				nRet = -1;
				break;
			}
		}
	}
	if ( nRet == SHRT_MAX )
		nRet = -1;
	return nRet;
}

/*************************************************************************
|*
|*	SwFEShell::SelectionToHeaven(), SelectionToHell()
|*
|*	Beschreibung		Objekt ueber/unter dem Dokument
|*
*************************************************************************/
// OD 25.06.2003 #108784#
// Note: only visible objects can be marked. Thus, objects with invisible
//       layer IDs have not to be considered.
//       If <SwFEShell> exists, layout exists!!
void SwFEShell::ChangeOpaque( SdrLayerID nLayerId )
{
	if ( Imp()->HasDrawView() )
	{
		const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
        const IDocumentDrawModelAccess* pIDDMA = getIDocumentDrawModelAccess();
        // OD 25.06.2003 #108784# - correct type of <nControls>
        for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
		{
            SdrObject* pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
            if( !pObj )
                continue;
            // OD 21.08.2003 #i18447# - no change of layer for controls
            // or group objects containing controls.
            // --> OD 2010-09-14 #i113730#
            // consider that a member of a drawing group has been selected.
            const SwContact* pContact = ::GetUserCall( pObj );
            ASSERT( pContact && pContact->GetMaster(), "<SwFEShell::ChangeOpaque(..)> - missing contact or missing master object at contact!" );
            const bool bControlObj = ( pContact && pContact->GetMaster() )
                                     ? ::CheckControlLayer( pContact->GetMaster() )
                                     : ::CheckControlLayer( pObj );
            // <--
            if ( !bControlObj && pObj->GetLayer() != nLayerId )
			{
				pObj->SetLayer( nLayerId );
				InvalidateWindows( SwRect( pObj->GetCurrentBoundRect() ) );
				if ( pObj->ISA(SwVirtFlyDrawObj) )
				{
					SwFmt *pFmt = ((SwVirtFlyDrawObj*)pObj)->GetFlyFrm()->GetFmt();
					SvxOpaqueItem aOpa( pFmt->GetOpaque() );
                    aOpa.SetValue(  nLayerId == pIDDMA->GetHellId() );
                    pFmt->SetFmtAttr( aOpa );
				}
			}
		}
		GetDoc()->SetModified();
	}
}

void SwFEShell::SelectionToHeaven()
{
    ChangeOpaque( getIDocumentDrawModelAccess()->GetHeavenId() );
}

void SwFEShell::SelectionToHell()
{
    ChangeOpaque( getIDocumentDrawModelAccess()->GetHellId() );
}

/*************************************************************************
|*
|*	SwFEShell::IsObjSelected(), IsFrmSelected()
|*
*************************************************************************/

sal_uInt16 SwFEShell::IsObjSelected() const
{
	if ( IsFrmSelected() || !Imp()->HasDrawView() )
		return 0;
	else
		return sal_uInt16( Imp()->GetDrawView()->GetMarkedObjectList().GetMarkCount() );
}

sal_Bool SwFEShell::IsFrmSelected() const
{
	if ( !Imp()->HasDrawView() )
		return sal_False;
	else
		return 0 != ::GetFlyFromMarked( &Imp()->GetDrawView()->GetMarkedObjectList(),
										(ViewShell*)this );
}

sal_Bool SwFEShell::IsObjSelected( const SdrObject& rObj ) const
{
	if ( IsFrmSelected() || !Imp()->HasDrawView() )
		return sal_False;
	else
		return Imp()->GetDrawView()
					->IsObjMarked( const_cast< SdrObject * >( &rObj ) );
}

sal_Bool SwFEShell::IsObjSameLevelWithMarked(const SdrObject* pObj) const
{
	if (pObj)
	{
		const SdrMarkList& aMarkList = Imp()->GetDrawView()->GetMarkedObjectList();
		if (aMarkList.GetMarkCount() == 0)
		{
			return sal_True;
		}
		SdrMark* pM=aMarkList.GetMark(0);
		if (pM)
		{
			SdrObject* pMarkObj = pM->GetMarkedSdrObj();
			if (pMarkObj && pMarkObj->GetUpGroup() == pObj->GetUpGroup())
				return sal_True;
		}
	}
	//Beenden des TextEditModus. Wenn gewuenscht (default wenn das Objekt
	//keinen Text mehr enthaelt und keine Attribute traegt) wird das
	//Objekt gel�scht. Alle anderen markierten Objekte bleiben erhalten.

	ASSERT( Imp()->HasDrawView() && Imp()->GetDrawView()->IsTextEdit(),
			"EndTextEdit an no Object" );

	StartAllAction();
	SdrView *pView = Imp()->GetDrawView();
	SdrObject *pObj = pView->GetTextEditObject();
	SdrObjUserCall* pUserCall;
	if( 0 != ( pUserCall = GetUserCall(pObj) ) )
	{
        SdrObject *pTmp = ((SwContact*)pUserCall)->GetMaster();
        if( !pTmp )
            pTmp = pObj;
        pUserCall->Changed( *pTmp, SDRUSERCALL_RESIZE, pTmp->GetLastBoundRect() );
	}
	if ( !pObj->GetUpGroup() )
	{
		if ( SDRENDTEXTEDIT_SHOULDBEDELETED == pView->SdrEndTextEdit(sal_True) )
		{
			if ( pView->GetMarkedObjectList().GetMarkCount() > 1 )
			{
				{
					SdrMarkList aSave( pView->GetMarkedObjectList() );
					aSave.DeleteMark( aSave.FindObject( pObj ) );
					if ( aSave.GetMarkCount() )
					{
						pView->UnmarkAll();
						pView->MarkObj( pObj, Imp()->GetPageView() );
					}
					DelSelectedObj();
					if ( aSave.GetMarkCount() )
					{
						for ( sal_uInt16 i = 0; i < aSave.GetMarkCount(); ++i )
							pView->MarkObj( aSave.GetMark( i )->GetMarkedSdrObj(),
											Imp()->GetPageView() );
					}
				}
			}
			else
				DelSelectedObj();
		}
	}
	else
		pView->SdrEndTextEdit();
	EndAllAction();
}

/*************************************************************************
|*
|*	SwFEShell::IsInsideSelectedObj()
|*
*************************************************************************/

int SwFEShell::IsInsideSelectedObj( const Point &rPt )
{
	if( Imp()->HasDrawView() )
	{
		SwDrawView *pDView = Imp()->GetDrawView();

		if( pDView->GetMarkedObjectList().GetMarkCount() &&
			pDView->IsMarkedObjHit( rPt ) )
		{
			return SDRHIT_OBJECT;
		}
	}
	return SDRHIT_NONE;
}

/*************************************************************************
|*
|*	SwFEShell::IsObjSelectable()
|*
*************************************************************************/

bool SwFEShell::IsObjSelectable( const Point& rPt )
{
	SET_CURR_SHELL(this);
#ifdef OLD
	if( Imp()->HasDrawView() )
		return Imp()->GetDrawView()->PickSomething( rPt, MINMOVE );
	return 0;
#else
	SwDrawView *pDView = Imp()->GetDrawView();
    bool bRet = false;
	if( pDView )
	{
		SdrObject* pObj;
		SdrPageView* pPV;
		sal_uInt16 nOld = pDView->GetHitTolerancePixel();
		pDView->SetHitTolerancePixel( pDView->GetMarkHdlSizePixel()/2 );

        bRet = 0 != pDView->PickObj( rPt, pDView->getHitTolLog(), pObj, pPV, SDRSEARCH_PICKMARKABLE );
		pDView->SetHitTolerancePixel( nOld );
	}
    return bRet;
#endif
}

// #107513#
// Test if there is a object at that position and if it should be selected.
sal_Bool SwFEShell::ShouldObjectBeSelected(const Point& rPt)
{
	SET_CURR_SHELL(this);
	SwDrawView *pDrawView = Imp()->GetDrawView();
	sal_Bool bRet(sal_False);

	if(pDrawView)
	{
		SdrObject* pObj;
		SdrPageView* pPV;
		sal_uInt16 nOld(pDrawView->GetHitTolerancePixel());

		pDrawView->SetHitTolerancePixel(pDrawView->GetMarkHdlSizePixel()/2);
		bRet = pDrawView->PickObj(rPt, pDrawView->getHitTolLog(), pObj, pPV, SDRSEARCH_PICKMARKABLE);
		pDrawView->SetHitTolerancePixel(nOld);

        if ( bRet && pObj )
		{
            const IDocumentDrawModelAccess* pIDDMA = getIDocumentDrawModelAccess();
            // --> OD 2009-12-30 #i89920#
            // Do not select object in background which is overlapping this text
            // at the given position.
            bool bObjInBackground( false );
            {
                if ( pObj->GetLayer() == pIDDMA->GetHellId() )
                {
                    const SwAnchoredObject* pAnchoredObj = ::GetUserCall( pObj )->GetAnchoredObj( pObj );
                    const SwFrmFmt& rFmt = pAnchoredObj->GetFrmFmt();
                    const SwFmtSurround& rSurround = rFmt.GetSurround();
                    if ( rSurround.GetSurround() == SURROUND_THROUGHT )
                    {
                        bObjInBackground = true;
                    }
                }
            }
            if ( bObjInBackground )
            {
                const SwPageFrm* pPageFrm = GetLayout()->GetPageAtPos( rPt );
                if( pPageFrm )
                {
                    const SwCntntFrm* pCntntFrm( pPageFrm->ContainsCntnt() );
                    while ( pCntntFrm )
                    {
                        if ( pCntntFrm->UnionFrm().IsInside( rPt ) )
                        {
                            const SwTxtFrm* pTxtFrm =
                                    dynamic_cast<const SwTxtFrm*>(pCntntFrm);
                            if ( pTxtFrm )
                            {
                                SwPosition* pPos =
                                    new SwPosition( *(pTxtFrm->GetTxtNode()) );
                                Point aTmpPt( rPt );
                                if ( pTxtFrm->GetKeyCrsrOfst( pPos, aTmpPt ) )
                                {
                                    SwRect aCursorCharRect;
                                    if ( pTxtFrm->GetCharRect( aCursorCharRect, *pPos ) )
                                    {
                                        if ( aCursorCharRect.IsOver( SwRect( pObj->GetLastBoundRect() ) ) )
                                        {
                                            bRet = sal_False;
                                        }
                                    }
                                }
                            }
                            else
                            {
                                bRet = sal_False;
                            }
                            break;
                        }

                        pCntntFrm = pCntntFrm->GetNextCntntFrm();
                    }
                }
            }
            // <--

            if ( bRet )
            {
                const SdrPage* pPage = pIDDMA->GetDrawModel()->GetPage(0);
                for(sal_uInt32 a(pObj->GetOrdNum() + 1); bRet && a < pPage->GetObjCount(); a++)
                {
                    SdrObject *pCandidate = pPage->GetObj(a);

                    if (pCandidate->ISA(SwVirtFlyDrawObj) &&
                       ( (SwVirtFlyDrawObj*)pCandidate)->GetCurrentBoundRect().IsInside(rPt) )
                    {
                        bRet = sal_False;
                    }
                }
            }
		}
	}

	return bRet;
}

/*************************************************************************
|*
|*	SwFEShell::GotoObj()
|*
|* 	Beschreibung		Wenn ein Obj selektiert ist, gehen wir von dessen
|* 		TopLeft aus, andernfalls von der Mitte des aktuellen CharRects.
|*
*************************************************************************/
/* ------------------------------------
 * Beinhaltet das Objekt ein Control oder Gruppen,
 * die nur aus Controls bestehen
 * --------------------------------------------------*/
sal_Bool lcl_IsControlGroup( const SdrObject *pObj )
{
	sal_Bool bRet = sal_False;
	if(pObj->ISA(SdrUnoObj))
		bRet = sal_True;
	else if( pObj->ISA( SdrObjGroup ) )
	{
		bRet = sal_True;
		const SdrObjList *pLst = ((SdrObjGroup*)pObj)->GetSubList();
		for ( sal_uInt16 i = 0; i < pLst->GetObjCount(); ++i )
			if( !::lcl_IsControlGroup( pLst->GetObj( i ) ) )
				return sal_False;
	}
	return bRet;
}

namespace
{
}


sal_Bool SwFEShell::GotoObj( sal_Bool bNext, sal_uInt16 /*GOTOOBJ_...*/ eType )
{
    const SdrObject* pBest = GetBestObject( bNext, eType );

	if ( !pBest )
        return sal_False;

    sal_Bool bFlyFrm = pBest->ISA(SwVirtFlyDrawObj);
    if( bFlyFrm )
    {
        SwVirtFlyDrawObj *pO = (SwVirtFlyDrawObj*)pBest;
        const SwRect& rFrm = pO->GetFlyFrm()->Frm();
        SelectObj( rFrm.Pos(), 0, (SdrObject*)pBest );
        if( !ActionPend() )
            MakeVisible( rFrm );
    }
    else
    {
        SelectObj( Point(), 0, (SdrObject*)pBest );
        if( !ActionPend() )
            MakeVisible( pBest->GetCurrentBoundRect() );
    }
	CallChgLnk();
    return sal_True;
}

/*************************************************************************
|*
|*	SwFEShell::BeginCreate()
|*
*************************************************************************/

sal_Bool SwFEShell::BeginCreate( sal_uInt16 /*SdrObjKind ?*/  eSdrObjectKind, const Point &rPos )
{
	sal_Bool bRet = sal_False;

	if ( !Imp()->HasDrawView() )
		Imp()->MakeDrawView();

	if ( GetPageNumber( rPos ) )
	{
		Imp()->GetDrawView()->SetCurrentObj( eSdrObjectKind );
		if ( eSdrObjectKind == OBJ_CAPTION )
			bRet = Imp()->GetDrawView()->BegCreateCaptionObj(
						rPos, Size( lMinBorder - MINFLY, lMinBorder - MINFLY ),
						GetOut() );
		else
			bRet = Imp()->GetDrawView()->BegCreateObj( rPos, GetOut() );
	}
	if ( bRet )
    {
        ::FrameNotify( this, FLY_DRAG_START );
    }
	return bRet;
}

sal_Bool SwFEShell::BeginCreate( sal_uInt16 /*SdrObjKind ?*/  eSdrObjectKind, sal_uInt32 eObjInventor,
							 const Point &rPos )
{
	sal_Bool bRet = sal_False;

	if ( !Imp()->HasDrawView() )
		Imp()->MakeDrawView();

	if ( GetPageNumber( rPos ) )
	{
		Imp()->GetDrawView()->SetCurrentObj( eSdrObjectKind, eObjInventor );
		bRet = Imp()->GetDrawView()->BegCreateObj( rPos, GetOut() );
	}
	if ( bRet )
		::FrameNotify( this, FLY_DRAG_START );
	return bRet;
}

/*************************************************************************
|*
|*	SwFEShell::MoveCreate()
|*
*************************************************************************/

void SwFEShell::MoveCreate( const Point &rPos )
{
	ASSERT( Imp()->HasDrawView(), "MoveCreate without DrawView?" );
	if ( GetPageNumber( rPos ) )
	{
		ScrollTo( rPos );
		Imp()->GetDrawView()->MovCreateObj( rPos );
		::FrameNotify( this, FLY_DRAG );
	}
}

/*************************************************************************
|*
|*	SwFEShell::EndCreate(), ImpEndCreate()
|*
*************************************************************************/

sal_Bool SwFEShell::EndCreate( sal_uInt16 eSdrCreateCmd )
{
	// Damit das Undo-Object aus der DrawEngine nicht bei uns
	// gespeichert wird, (wir erzeugen ein eigenes Undo-Object!) hier kurz
	// das Undo abschalten
	ASSERT( Imp()->HasDrawView(), "EndCreate without DrawView?" );
	if( !Imp()->GetDrawView()->IsGroupEntered() )
    {
        GetDoc()->GetIDocumentUndoRedo().DoDrawUndo(false);
    }
	sal_Bool bCreate = Imp()->GetDrawView()->EndCreateObj(
									SdrCreateCmd( eSdrCreateCmd ) );
	return ImpEndCreate();
}




/*************************************************************************
|*
|*	SwFEShell::BreakCreate()
|*
*************************************************************************/

void SwFEShell::BreakCreate()
{
	ASSERT( Imp()->HasDrawView(), "BreakCreate without DrawView?" );
	Imp()->GetDrawView()->BrkCreateObj();
	::FrameNotify( this, FLY_DRAG_END );
}

/*************************************************************************
|*
|*	SwFEShell::IsDrawCreate()
|*
*************************************************************************/

sal_Bool SwFEShell::IsDrawCreate() const
{
	return Imp()->HasDrawView() ? Imp()->GetDrawView()->IsCreateObj() : sal_False;
}

/*************************************************************************
|*
|*	SwFEShell::BeginMark()
|*
*************************************************************************/

sal_Bool SwFEShell::BeginMark( const Point &rPos )
{
	if ( !Imp()->HasDrawView() )
		Imp()->MakeDrawView();

	if ( GetPageNumber( rPos ) )
	{
		SwDrawView* pDView = Imp()->GetDrawView();

		if (pDView->HasMarkablePoints())
			return pDView->BegMarkPoints( rPos );
		else
			return pDView->BegMarkObj( rPos );
	}
	else
		return sal_False;
}

/*************************************************************************
|*
|*	SwFEShell::MoveMark()
|*
*************************************************************************/

void SwFEShell::MoveMark( const Point &rPos )
{
	ASSERT( Imp()->HasDrawView(), "MoveMark without DrawView?" );

	if ( GetPageNumber( rPos ) )
	{
		ScrollTo( rPos );
		SwDrawView* pDView = Imp()->GetDrawView();
//		Imp()->GetDrawView()->MovMarkObj( rPos );

		if (pDView->IsInsObjPoint())
			pDView->MovInsObjPoint( rPos );
		else if (pDView->IsMarkPoints())
			pDView->MovMarkPoints( rPos );
		else
			pDView->MovAction( rPos );
	}
}

/*************************************************************************
|*
|*	SwFEShell::EndMark()
|*
*************************************************************************/

sal_Bool SwFEShell::EndMark()
{
	sal_Bool bRet = sal_False;
	ASSERT( Imp()->HasDrawView(), "EndMark without DrawView?" );

	if (Imp()->GetDrawView()->IsMarkObj())
	{
		bRet = Imp()->GetDrawView()->EndMarkObj();

		if ( bRet )
		{
			sal_Bool bShowHdl = sal_False;
			SwDrawView* pDView = Imp()->GetDrawView();
			//Rahmen werden auf diese Art nicht Selektiert, es sein denn es
			//ist nur ein Rahmen.
			SdrMarkList &rMrkList = (SdrMarkList&)pDView->GetMarkedObjectList();
			SwFlyFrm* pOldSelFly = ::GetFlyFromMarked( &rMrkList, this );

			if ( rMrkList.GetMarkCount() > 1 )
				for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
				{
					SdrObject *pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
					if( pObj->ISA(SwVirtFlyDrawObj) )
					{
						if ( !bShowHdl )
						{
							//HMHpDView->HideMarkHdl();
							bShowHdl = sal_True;
						}
						rMrkList.DeleteMark( i );
						--i;	//keinen auslassen.
					}
				}

			if( bShowHdl )
			{
				pDView->MarkListHasChanged();
				pDView->AdjustMarkHdl();
				//HMHpDView->ShowMarkHdl();
			}

			if ( rMrkList.GetMarkCount() )
				::lcl_GrabCursor(this, pOldSelFly);
			else
				bRet = sal_False;
		}
		if ( bRet )
			::FrameNotify( this, FLY_DRAG_START );
	}
	else
	{
		if (Imp()->GetDrawView()->IsMarkPoints())
			bRet = Imp()->GetDrawView()->EndMarkPoints();
	}

	SetChainMarker();
	return bRet;
}

/*************************************************************************
|*
|*	SwFEShell::BreakSelect()
|*
*************************************************************************/


/*************************************************************************
|*
|*	SwFEShell::ChgAnchor()
|*
*************************************************************************/

void SwFEShell::ChgAnchor( int eAnchorId, sal_Bool bSameOnly, sal_Bool bPosCorr )
{
	ASSERT( Imp()->HasDrawView(), "ChgAnchor without DrawView?" );
	const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
	if( rMrkList.GetMarkCount() &&
		!rMrkList.GetMark( 0 )->GetMarkedSdrObj()->GetUpGroup() )
	{
		StartAllAction();

        if( GetDoc()->ChgAnchor( rMrkList, (RndStdIds)eAnchorId, bSameOnly, bPosCorr ))
			Imp()->GetDrawView()->UnmarkAll();

		EndAllAction();

		::FrameNotify( this, FLY_DRAG );
	}
}

/*************************************************************************
|*
|*	SwFEShell::DelSelectedObj()
|*
*************************************************************************/

void SwFEShell::DelSelectedObj()
{
	ASSERT( Imp()->HasDrawView(), "DelSelectedObj(), no DrawView available" );
	if ( Imp()->HasDrawView() )
	{
		StartAllAction();
		Imp()->GetDrawView()->DeleteMarked();
		EndAllAction();
		::FrameNotify( this, FLY_DRAG_END );
	}
}

/*************************************************************************
|*
|*	SwFEShell::GetObjSize(), GetAnchorObjDiff()
|*
|*	Beschreibung		Fuer die Statuszeile zum Erfragen der aktuellen
|*						Verhaeltnisse
|*
*************************************************************************/

Size SwFEShell::GetObjSize() const
{
	Rectangle aRect;
	if ( Imp()->HasDrawView() )
	{
		if ( Imp()->GetDrawView()->IsAction() )
			Imp()->GetDrawView()->TakeActionRect( aRect );
		else
			aRect = Imp()->GetDrawView()->GetAllMarkedRect();
	}
	return aRect.GetSize();
}

Point SwFEShell::GetAnchorObjDiff() const
{
	const SdrView *pView = Imp()->GetDrawView();
	ASSERT( pView, "GetAnchorObjDiff without DrawView?" );

	Rectangle aRect;
	if ( Imp()->GetDrawView()->IsAction() )
		Imp()->GetDrawView()->TakeActionRect( aRect );
	else
		aRect = Imp()->GetDrawView()->GetAllMarkedRect();

	Point aRet( aRect.TopLeft() );

	if ( IsFrmSelected() )
	{
		SwFlyFrm *pFly = FindFlyFrm();
        aRet -= pFly->GetAnchorFrm()->Frm().Pos();
	}
	else
	{
		const SdrObject *pObj = pView->GetMarkedObjectList().GetMarkCount() == 1 ?
								pView->GetMarkedObjectList().GetMark(0)->GetMarkedSdrObj() : 0;
		if ( pObj )
			aRet -= pObj->GetAnchorPos();
	}

	return aRet;
}

Point SwFEShell::GetObjAbsPos() const
{
	ASSERT( Imp()->GetDrawView(), "GetObjAbsPos() without DrawView?" );
	return Imp()->GetDrawView()->GetDragStat().GetActionRect().TopLeft();
}



/*************************************************************************
|*
|*	SwFEShell::IsGroupSelected()
|*
*************************************************************************/

sal_Bool SwFEShell::IsGroupSelected()
{
	if ( IsObjSelected() )
	{
		const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
		for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
		{
			SdrObject *pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
            // OD 30.06.2003 #108784# - consider 'virtual' drawing objects.
            // Thus, use corresponding method instead of checking type.
            if ( pObj->IsGroupObject() &&
                 // --> FME 2004-12-08 #i38505# No ungroup allowed for 3d objects
                 !pObj->Is3DObj() &&
                 // <--
                 FLY_AS_CHAR != ((SwDrawContact*)GetUserCall(pObj))->
                                      GetFmt()->GetAnchor().GetAnchorId() )
            {
				return sal_True;
            }
		}
	}
	return sal_False;
}

// OD 27.06.2003 #108784# - change return type.
// OD 27.06.2003 #108784# - adjustments for drawing objects in header/footer:
//      allow group, only if all selected objects are in the same header/footer
//      or not in header/footer.
bool SwFEShell::IsGroupAllowed() const
{
    bool bIsGroupAllowed = false;
	if ( IsObjSelected() > 1 )
	{
        bIsGroupAllowed = true;
        const SdrObject* pUpGroup = 0L;
        const SwFrm* pHeaderFooterFrm = 0L;
		const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
        for ( sal_uInt16 i = 0; bIsGroupAllowed && i < rMrkList.GetMarkCount(); ++i )
		{
            const SdrObject* pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
            if ( i )
                bIsGroupAllowed = pObj->GetUpGroup() == pUpGroup;
			else
				pUpGroup = pObj->GetUpGroup();

            if ( bIsGroupAllowed )
            {
                SwFrmFmt* pFrmFmt( ::FindFrmFmt( const_cast<SdrObject*>(pObj) ) );
                if ( !pFrmFmt )
                {
                    ASSERT( false,
                            "<SwFEShell::IsGroupAllowed()> - missing frame format" );
                    bIsGroupAllowed = false;
                }
                else if ( FLY_AS_CHAR == pFrmFmt->GetAnchor().GetAnchorId() )
                {
                    bIsGroupAllowed = false;
                }
            }

            // OD 27.06.2003 #108784# - check, if all selected objects are in the
            // same header/footer or not in header/footer.
            if ( bIsGroupAllowed )
            {
                const SwFrm* pAnchorFrm = 0L;
                if ( pObj->ISA(SwVirtFlyDrawObj) )
                {
                    const SwFlyFrm* pFlyFrm =
                            static_cast<const SwVirtFlyDrawObj*>(pObj)->GetFlyFrm();
                    if ( pFlyFrm )
                    {
                        pAnchorFrm = pFlyFrm->GetAnchorFrm();
                    }
                }
                else
                {
                    SwDrawContact* pDrawContact = static_cast<SwDrawContact*>(GetUserCall( pObj ));
                    if ( pDrawContact )
                    {
                        pAnchorFrm = pDrawContact->GetAnchorFrm( pObj );
                    }
                }
                if ( pAnchorFrm )
                {
                    if ( i )
                    {
                        bIsGroupAllowed =
                            ( pAnchorFrm->FindFooterOrHeader() == pHeaderFooterFrm );
                    }
                    else
                    {
                        pHeaderFooterFrm = pAnchorFrm->FindFooterOrHeader();
                    }
                }
            }

		}
	}

    return bIsGroupAllowed;
}

/*************************************************************************
|*
|*	SwFEShell::GroupSelection()
|*
|*	Beschreibung		Die Gruppe bekommt den Anker und das Contactobjekt
|* 						des ersten in der Selektion
|*
*************************************************************************/

void SwFEShell::GroupSelection()
{
	if ( IsGroupAllowed() )
	{
		StartAllAction();
		StartUndo( UNDO_START );

		GetDoc()->GroupSelection( *Imp()->GetDrawView() );

		EndUndo( UNDO_END );
		EndAllAction();
	}
}

/*************************************************************************
|*
|*	SwFEShell::UnGroupSelection()
|*
|*	Beschreibung		Die Einzelobjekte bekommen eine Kopie vom Anker und
|* 						Contactobjekt der Gruppe.
|*
*************************************************************************/

void SwFEShell::UnGroupSelection()
{
	if ( IsGroupSelected() )
	{
		StartAllAction();
		StartUndo( UNDO_START );

		GetDoc()->UnGroupSelection( *Imp()->GetDrawView() );

		EndUndo( UNDO_END );
		EndAllAction();
	}
}

/*************************************************************************
|*
|*	SwFEShell::MirrorSelection()
|*
*************************************************************************/

void SwFEShell::MirrorSelection( sal_Bool bHorizontal )
{
	SdrView *pView = Imp()->GetDrawView();
	if ( IsObjSelected() && pView->IsMirrorAllowed() )
	{
		if ( bHorizontal )
			pView->MirrorAllMarkedHorizontal();
		else
			pView->MirrorAllMarkedVertical();
	}
}

// springe zum benannten Rahmen (Grafik/OLE)

sal_Bool SwFEShell::GotoFly( const String& rName, FlyCntType eType, sal_Bool bSelFrm )
{
	sal_Bool bRet = sal_False;
static sal_uInt8 __READONLY_DATA aChkArr[ 4 ] = {
			 /* FLYCNTTYPE_ALL */ 	0,
			 /* FLYCNTTYPE_FRM */	ND_TEXTNODE,
			 /* FLYCNTTYPE_GRF */	ND_GRFNODE,
			 /* FLYCNTTYPE_OLE */	ND_OLENODE
			};

	const SwFlyFrmFmt* pFlyFmt = pDoc->FindFlyByName( rName, aChkArr[ eType]);
	if( pFlyFmt )
	{
		SET_CURR_SHELL( this );

		SwFlyFrm* pFrm = SwIterator<SwFlyFrm,SwFmt>::FirstElement( *pFlyFmt );
		if( pFrm )
		{
			if( bSelFrm )
			{
                SelectObj( pFrm->Frm().Pos(), 0, pFrm->GetVirtDrawObj() );
				if( !ActionPend() )
					MakeVisible( pFrm->Frm() );
			}
			else
			{
                // --> OD 2004-06-11 #i28701# - no format here
//                pFrm->GetAnchorFrm()->Calc();
				SwCntntFrm *pCFrm = pFrm->ContainsCntnt();
				if ( pCFrm )
				{
					SwCntntNode	*pCNode = pCFrm->GetNode();
					ClearMark();
					SwPaM* pCrsr = GetCrsr();

					pCrsr->GetPoint()->nNode = *pCNode;
					pCrsr->GetPoint()->nContent.Assign( pCNode, 0 );

					SwRect& rChrRect = (SwRect&)GetCharRect();
					rChrRect = pFrm->Prt();
					rChrRect.Pos() += pFrm->Frm().Pos();
					GetCrsrDocPos() = rChrRect.Pos();
				}
			}
			bRet = sal_True;
		}
	}
	return bRet;
}

sal_uInt16 SwFEShell::GetFlyCount( FlyCntType eType ) const
{
	return GetDoc()->GetFlyCount(eType);
}




// zeige das akt. selektierte "Object" an
void SwFEShell::MakeSelVisible()
{
    if ( Imp()->HasDrawView() &&
         Imp()->GetDrawView()->GetMarkedObjectList().GetMarkCount() )
    {
        GetCurrFrm(); // just to trigger formatting in case the selected object is not formatted.
        MakeVisible( Imp()->GetDrawView()->GetAllMarkedRect() );
    }
    else
        SwCrsrShell::MakeSelVisible();
}


//Welcher Schutz ist am selektierten Objekt gesetzt?
sal_uInt8 SwFEShell::IsSelObjProtected( sal_uInt16 eType ) const
{
	int nChk = 0;
	const bool bParent = (eType & FLYPROTECT_PARENT);
	if( Imp()->HasDrawView() )
	{
		const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
		for( sal_uLong i = rMrkList.GetMarkCount(); i; )
		{
			SdrObject *pObj = rMrkList.GetMark( --i )->GetMarkedSdrObj();
			if( !bParent )
			{
				nChk |= ( pObj->IsMoveProtect()	? FLYPROTECT_POS : 0 ) |
						( pObj->IsResizeProtect()? FLYPROTECT_SIZE : 0 );

				if( pObj->ISA(SwVirtFlyDrawObj) )
				{
					SwFlyFrm *pFly = ((SwVirtFlyDrawObj*)pObj)->GetFlyFrm();
					if ( (FLYPROTECT_CONTENT & eType) && pFly->GetFmt()->GetProtect().IsCntntProtected() )
						nChk |= FLYPROTECT_CONTENT;

					if ( pFly->Lower() && pFly->Lower()->IsNoTxtFrm() )
					{
						SwOLENode *pNd = ((SwCntntFrm*)pFly->Lower())->GetNode()->GetOLENode();
                        uno::Reference < embed::XEmbeddedObject > xObj( pNd ? pNd->GetOLEObj().GetOleRef() : 0 );
						if ( xObj.is() )
						{
                            // TODO/LATER: use correct aspect
                            const bool bNeverResize = (embed::EmbedMisc::EMBED_NEVERRESIZE & xObj->getStatus( embed::Aspects::MSOLE_CONTENT ));
                            if ( ( (FLYPROTECT_CONTENT & eType) || (FLYPROTECT_SIZE & eType) ) && bNeverResize )
                            {
                                nChk |= FLYPROTECT_SIZE;
                                nChk |= FLYPROTECT_FIXED;
                            }

                            // set FLYPROTECT_POS if it is a Math object anchored 'as char' and baseline alignment is activated
                            const bool bProtectMathPos = SotExchange::IsMath( xObj->getClassID() )
                                    && FLY_AS_CHAR == pFly->GetFmt()->GetAnchor().GetAnchorId()
                                    && pDoc->get( IDocumentSettingAccess::MATH_BASELINE_ALIGNMENT );
                            if ((FLYPROTECT_POS & eType) && bProtectMathPos)
                                nChk |= FLYPROTECT_POS;
						}
					}
				}
				nChk &= eType;
				if( nChk == eType )
					return static_cast<sal_uInt8>(eType);
			}
            const SwFrm* pAnch;
			if( pObj->ISA(SwVirtFlyDrawObj) )
                pAnch = ( (SwVirtFlyDrawObj*)pObj )->GetFlyFrm()->GetAnchorFrm();
			else
			{
				SwDrawContact* pTmp = (SwDrawContact*)GetUserCall(pObj);
                pAnch = pTmp ? pTmp->GetAnchorFrm( pObj ) : NULL;
			}
			if( pAnch && pAnch->IsProtected() )
				return static_cast<sal_uInt8>(eType);
		}
	}
	return static_cast<sal_uInt8>(nChk);
}

sal_Bool SwFEShell::GetObjAttr( SfxItemSet &rSet ) const
{
	if ( !IsObjSelected() )
		return sal_False;

	const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
	for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
	{
		SdrObject *pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
		SwDrawContact *pContact = (SwDrawContact*)GetUserCall(pObj);
        // --> OD 2007-07-24 #143008# - make code robust
        ASSERT( pContact, "<SwFEShell::GetObjAttr(..)> - missing <pContact> - please inform OD." );
        if ( pContact )
        {
            if ( i )
                rSet.MergeValues( pContact->GetFmt()->GetAttrSet() );
            else
                rSet.Put( pContact->GetFmt()->GetAttrSet() );
        }
        // <--
	}
	return sal_True;
}

sal_Bool SwFEShell::SetObjAttr( const SfxItemSet& rSet )
{
	SET_CURR_SHELL( this );

	if ( !rSet.Count() )
	{	ASSERT( sal_False, "SetObjAttr, empty set." );
		return sal_False;
	}

	StartAllAction();
	StartUndo( UNDO_INSATTR );

	const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
	for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
	{
		SdrObject *pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
		SwDrawContact *pContact = (SwDrawContact*)GetUserCall(pObj);
		GetDoc()->SetAttr( rSet, *pContact->GetFmt() );
	}

	EndUndo( UNDO_INSATTR );
	EndAllActionAndCall();
	GetDoc()->SetModified();
	return sal_True;
}

sal_Bool SwFEShell::IsAlignPossible() const
{
	sal_uInt16 nCnt;
	if ( 0 < (nCnt = IsObjSelected()) )
	{
		sal_Bool bRet = sal_True;
		if ( nCnt == 1 )
		{
			SdrObject *pO = Imp()->GetDrawView()->GetMarkedObjectList().GetMark(0)->GetMarkedSdrObj();
			SwDrawContact *pC = (SwDrawContact*)GetUserCall(pO);
            //only as character bound drawings can be aligned
            bRet = (pC->GetFmt()->GetAnchor().GetAnchorId() == FLY_AS_CHAR);
		}
		if ( bRet )
			return Imp()->GetDrawView()->IsAlignPossible();
	}
	return sal_False;
}


//Temporaerer Fix bis SS von JOE da ist
void SwFEShell::CheckUnboundObjects()
{
	SET_CURR_SHELL( this );

	const SdrMarkList &rMrkList = Imp()->GetDrawView()->GetMarkedObjectList();
	for ( sal_uInt16 i = 0; i < rMrkList.GetMarkCount(); ++i )
	{
		SdrObject *pObj = rMrkList.GetMark( i )->GetMarkedSdrObj();
		if ( !GetUserCall(pObj) )
		{
			const Rectangle &rBound = pObj->GetSnapRect();
			const Point aPt( rBound.TopLeft() );
			const SwFrm *pPage = GetLayout()->Lower();
			const SwFrm *pLast = pPage;
			while ( pPage && !pPage->Frm().IsInside( aPt ) )
			{
				if ( aPt.Y() > pPage->Frm().Bottom() )
					pLast = pPage;
				pPage = pPage->GetNext();
			}
			if ( !pPage )
				pPage = pLast;
			ASSERT( pPage, "Page not found." );

			//Fremde Identifier sollen in den Default laufen.
			//Ueberschneidungen sind moeglich!!
			sal_uInt16 nIdent =
					Imp()->GetDrawView()->GetCurrentObjInventor() == SdrInventor ?
							Imp()->GetDrawView()->GetCurrentObjIdentifier() : 0xFFFF;

			SwFmtAnchor aAnch;
			const SwFrm *pAnch = 0;
			{
			pAnch = ::FindAnchor( pPage, aPt, sal_True );
			SwPosition aPos( *((SwCntntFrm*)pAnch)->GetNode() );
            aAnch.SetType( FLY_AT_PARA );
			aAnch.SetAnchor( &aPos );
			((SwRect&)GetCharRect()).Pos() = aPt;
			}

			//Erst hier die Action, damit das GetCharRect aktuelle Werte liefert.
			StartAllAction();

			SfxItemSet aSet( GetAttrPool(), RES_FRM_SIZE, RES_FRM_SIZE,
											RES_SURROUND, RES_ANCHOR, 0 );
			aSet.Put( aAnch );

			Point aRelNullPt;

			if( OBJ_CAPTION == nIdent )
				aRelNullPt = ((SdrCaptionObj*)pObj)->GetTailPos();
			else
				aRelNullPt = rBound.TopLeft();

			aSet.Put( aAnch );
			aSet.Put( SwFmtSurround( SURROUND_THROUGHT ) );
            SwFrmFmt* pFmt = getIDocumentLayoutAccess()->MakeLayoutFmt( RND_DRAW_OBJECT, &aSet );

			SwDrawContact *pContact = new SwDrawContact(
											(SwDrawFrmFmt*)pFmt, pObj );

            // --> OD 2004-11-22 #i35635#
            pContact->MoveObjToVisibleLayer( pObj );
            // <--
            pContact->ConnectToLayout();

			EndAllAction();
		}
	}
}

void SwFEShell::SetCalcFieldValueHdl(Outliner* pOutliner)
{
	GetDoc()->SetCalcFieldValueHdl(pOutliner);
}



int SwFEShell::Chainable( SwRect &rRect, const SwFrmFmt &rSource,
							const Point &rPt ) const
{
	rRect.Clear();

	//Die Source darf noch keinen Follow haben.
	const SwFmtChain &rChain = rSource.GetChain();
	if ( rChain.GetNext() )
		return SW_CHAIN_SOURCE_CHAINED;

	if( Imp()->HasDrawView() )
	{
		SdrObject* pObj;
		SdrPageView* pPView;
		SwDrawView *pDView = (SwDrawView*)Imp()->GetDrawView();
		const sal_uInt16 nOld = pDView->GetHitTolerancePixel();
		pDView->SetHitTolerancePixel( 0 );
		if( pDView->PickObj( rPt, pDView->getHitTolLog(), pObj, pPView, SDRSEARCH_PICKMARKABLE ) &&
			pObj->ISA(SwVirtFlyDrawObj) )
		{
			SwFlyFrm *pFly = ((SwVirtFlyDrawObj*)pObj)->GetFlyFrm();
			rRect = pFly->Frm();

			//Ziel darf natuerlich nicht gleich Source sein und es
			//darf keine geschlossene Kette entstehen.
			SwFrmFmt *pFmt = pFly->GetFmt();
			return GetDoc()->Chainable(rSource, *pFmt);
		}
		pDView->SetHitTolerancePixel( nOld );
	}
	return SW_CHAIN_NOT_FOUND;
}

int SwFEShell::Chain( SwFrmFmt &rSource, const SwFrmFmt &rDest )
{
    return GetDoc()->Chain(rSource, rDest);
}

int SwFEShell::Chain( SwFrmFmt &rSource, const Point &rPt )
{
	SwRect aDummy;
	int nErr = Chainable( aDummy, rSource, rPt );
	if ( !nErr )
	{
		StartAllAction();
		SdrObject* pObj;
		SdrPageView* pPView;
		SwDrawView *pDView = (SwDrawView*)Imp()->GetDrawView();
		const sal_uInt16 nOld = pDView->GetHitTolerancePixel();
		pDView->SetHitTolerancePixel( 0 );
		pDView->PickObj( rPt, pDView->getHitTolLog(), pObj, pPView, SDRSEARCH_PICKMARKABLE );
		pDView->SetHitTolerancePixel( nOld );
		SwFlyFrm *pFly = ((SwVirtFlyDrawObj*)pObj)->GetFlyFrm();

		SwFlyFrmFmt *pFmt = (SwFlyFrmFmt*)pFly->GetFmt();
		GetDoc()->Chain(rSource, *pFmt);
		EndAllAction();
		SetChainMarker();
	}
	return nErr;
}

void SwFEShell::Unchain( SwFrmFmt &rFmt )
{
	StartAllAction();
	GetDoc()->Unchain(rFmt);
	EndAllAction();
}


void SwFEShell::HideChainMarker()
{
	if ( pChainFrom )
	{
		delete pChainFrom;
		delete pChainTo;
		pChainTo = 0L;
	}
}

void SwFEShell::SetChainMarker()
{
	sal_Bool bDelFrom = sal_True,
			 bDelTo	  = sal_True;
	if ( IsFrmSelected() )
	{
		SwFlyFrm *pFly = FindFlyFrm();

		if ( pFly->GetPrevLink() )
		{
			bDelFrom = sal_False;
			const SwFrm *pPre = pFly->GetPrevLink();

			Point aStart( pPre->Frm().Right(), pPre->Frm().Bottom());
			Point aEnd(pFly->Frm().Pos());

			if ( !pChainFrom )
			{
				pChainFrom = new SdrDropMarkerOverlay( *GetDrawView(), aStart, aEnd );
			}
		}
		if ( pFly->GetNextLink() )
		{
			bDelTo = sal_False;
			const SwFlyFrm *pNxt = pFly->GetNextLink();

			Point aStart( pFly->Frm().Right(), pFly->Frm().Bottom());
			Point aEnd(pNxt->Frm().Pos());

			if ( !pChainTo )
			{
				pChainTo = new SdrDropMarkerOverlay( *GetDrawView(), aStart, aEnd );
			}
		}
	}

	if ( bDelFrom )
	{
		delete pChainFrom, pChainFrom = 0;
	}

	if ( bDelTo )
	{
		delete pChainTo,   pChainTo = 0;
	}
}

long SwFEShell::GetSectionWidth( SwFmt& rFmt ) const
{
	SwFrm *pFrm = GetCurrFrm();
	// Steht der Cursor z.Z. in einem SectionFrm?
	if( pFrm && pFrm->IsInSct() )
	{
		SwSectionFrm* pSect = pFrm->FindSctFrm();
		do
		{
			// Ist es der Gewuenschte?
			if( pSect->KnowsFormat( rFmt ) )
				return pSect->Frm().Width();
			// fuer geschachtelte Bereiche
			pSect = pSect->GetUpper()->FindSctFrm();
		}
		while( pSect );
	}
	SwIterator<SwSectionFrm,SwFmt> aIter( rFmt );
    for ( SwSectionFrm* pSct = aIter.First(); pSct; pSct = aIter.Next() )
    {
        if( !pSct->IsFollow() )
        {
            return pSct->Frm().Width();
        }
    }
	return 0;
}

void SwFEShell::CreateDefaultShape( sal_uInt16 /*SdrObjKind ?*/ eSdrObjectKind, const Rectangle& rRect,
                sal_uInt16 nSlotId)
{
    SdrView* pDrawView = GetDrawView();
    SdrModel* pDrawModel = pDrawView->GetModel();
    SdrObject* pObj = SdrObjFactory::MakeNewObject(
        SdrInventor, eSdrObjectKind,
        0L, pDrawModel);

	if(pObj)
	{
        Rectangle aRect(rRect);
        if(OBJ_CARC == eSdrObjectKind || OBJ_CCUT == eSdrObjectKind)
        {
            // force quadratic
            if(aRect.GetWidth() > aRect.GetHeight())
            {
                aRect = Rectangle(
                    Point(aRect.Left() + ((aRect.GetWidth() - aRect.GetHeight()) / 2), aRect.Top()),
                    Size(aRect.GetHeight(), aRect.GetHeight()));
            }
            else
            {
                aRect = Rectangle(
                    Point(aRect.Left(), aRect.Top() + ((aRect.GetHeight() - aRect.GetWidth()) / 2)),
                    Size(aRect.GetWidth(), aRect.GetWidth()));
            }
        }
        pObj->SetLogicRect(aRect);

        if(pObj->ISA(SdrCircObj))
		{
            SfxItemSet aAttr(pDrawModel->GetItemPool());
			aAttr.Put(SdrCircStartAngleItem(9000));
			aAttr.Put(SdrCircEndAngleItem(0));
			pObj->SetMergedItemSet(aAttr);
        }
        else if(pObj->ISA(SdrPathObj))
		{
			basegfx::B2DPolyPolygon aPoly;

            switch(eSdrObjectKind)
			{
                case OBJ_PATHLINE:
				{
					basegfx::B2DPolygon aInnerPoly;

					aInnerPoly.append(basegfx::B2DPoint(aRect.Left(), aRect.Bottom()));

					const basegfx::B2DPoint aCenterBottom(aRect.Center().X(), aRect.Bottom());
					aInnerPoly.appendBezierSegment(
						aCenterBottom,
						aCenterBottom,
						basegfx::B2DPoint(aRect.Center().X(), aRect.Center().Y()));

					const basegfx::B2DPoint aCenterTop(aRect.Center().X(), aRect.Top());
					aInnerPoly.appendBezierSegment(
						aCenterTop,
						aCenterTop,
						basegfx::B2DPoint(aRect.Right(), aRect.Top()));

					aInnerPoly.setClosed(true);
					aPoly.append(aInnerPoly);
                }
                break;
                case OBJ_FREELINE:
				{
					basegfx::B2DPolygon aInnerPoly;

					aInnerPoly.append(basegfx::B2DPoint(aRect.Left(), aRect.Bottom()));

					aInnerPoly.appendBezierSegment(
						basegfx::B2DPoint(aRect.Left(), aRect.Top()),
						basegfx::B2DPoint(aRect.Center().X(), aRect.Top()),
						basegfx::B2DPoint(aRect.Center().X(), aRect.Center().Y()));

					aInnerPoly.appendBezierSegment(
						basegfx::B2DPoint(aRect.Center().X(), aRect.Bottom()),
						basegfx::B2DPoint(aRect.Right(), aRect.Bottom()),
						basegfx::B2DPoint(aRect.Right(), aRect.Top()));

					aInnerPoly.append(basegfx::B2DPoint(aRect.Right(), aRect.Bottom()));
					aInnerPoly.setClosed(true);
					aPoly.append(aInnerPoly);
                }
                break;
                case OBJ_POLY:
                case OBJ_PLIN:
				{
					basegfx::B2DPolygon aInnerPoly;
                    sal_Int32 nWdt(aRect.GetWidth());
                    sal_Int32 nHgt(aRect.GetHeight());

					aInnerPoly.append(basegfx::B2DPoint(aRect.Left(), aRect.Bottom()));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Left() + (nWdt * 30) / 100, aRect.Top() + (nHgt * 70) / 100));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Left(), aRect.Top() + (nHgt * 15) / 100));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Left() + (nWdt * 65) / 100, aRect.Top()));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Left() + nWdt, aRect.Top() + (nHgt * 30) / 100));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Left() + (nWdt * 80) / 100, aRect.Top() + (nHgt * 50) / 100));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Left() + (nWdt * 80) / 100, aRect.Top() + (nHgt * 75) / 100));
					aInnerPoly.append(basegfx::B2DPoint(aRect.Bottom(), aRect.Right()));

                    if(OBJ_PLIN == eSdrObjectKind)
					{
						aInnerPoly.append(basegfx::B2DPoint(aRect.Center().X(), aRect.Bottom()));
					}
					else
					{
						aInnerPoly.setClosed(true);
					}

					aPoly.append(aInnerPoly);
                }
                break;
                case OBJ_LINE :
                {
					sal_Int32 nYMiddle((aRect.Top() + aRect.Bottom()) / 2);
					basegfx::B2DPolygon aTempPoly;
					aTempPoly.append(basegfx::B2DPoint(aRect.TopLeft().X(), nYMiddle));
					aTempPoly.append(basegfx::B2DPoint(aRect.BottomRight().X(), nYMiddle));
					aPoly.append(aTempPoly);
                }
                break;
			}

			((SdrPathObj*)pObj)->SetPathPoly(aPoly);
		}
        else if(pObj->ISA(SdrCaptionObj))
        {
            sal_Bool bVerticalText = ( SID_DRAW_TEXT_VERTICAL == nSlotId ||
                                            SID_DRAW_CAPTION_VERTICAL == nSlotId );
            ((SdrTextObj*)pObj)->SetVerticalWriting(bVerticalText);
            if(bVerticalText)
            {
                SfxItemSet aSet(pObj->GetMergedItemSet());
                aSet.Put(SdrTextVertAdjustItem(SDRTEXTVERTADJUST_CENTER));
                aSet.Put(SdrTextHorzAdjustItem(SDRTEXTHORZADJUST_RIGHT));
                pObj->SetMergedItemSet(aSet);
            }

            ((SdrCaptionObj*)pObj)->SetLogicRect(aRect);
            ((SdrCaptionObj*)pObj)->SetTailPos(
                aRect.TopLeft() - Point(aRect.GetWidth() / 2, aRect.GetHeight() / 2));
        }
        else if(pObj->ISA(SdrTextObj))
        {
            SdrTextObj* pText = (SdrTextObj*)pObj;
            pText->SetLogicRect(aRect);

            sal_Bool bVertical = (SID_DRAW_TEXT_VERTICAL == nSlotId);
            sal_Bool bMarquee = (SID_DRAW_TEXT_MARQUEE == nSlotId);

			pText->SetVerticalWriting(bVertical);

			if(bVertical)
			{
                SfxItemSet aSet(pDrawModel->GetItemPool());
				aSet.Put(SdrTextAutoGrowWidthItem(sal_True));
				aSet.Put(SdrTextAutoGrowHeightItem(sal_False));
				aSet.Put(SdrTextVertAdjustItem(SDRTEXTVERTADJUST_TOP));
				aSet.Put(SdrTextHorzAdjustItem(SDRTEXTHORZADJUST_RIGHT));
				pText->SetMergedItemSet(aSet);
			}

			if(bMarquee)
			{
                SfxItemSet aSet(pDrawModel->GetItemPool(), SDRATTR_MISC_FIRST, SDRATTR_MISC_LAST);
				aSet.Put( SdrTextAutoGrowWidthItem( sal_False ) );
				aSet.Put( SdrTextAutoGrowHeightItem( sal_False ) );
				aSet.Put( SdrTextAniKindItem( SDRTEXTANI_SLIDE ) );
				aSet.Put( SdrTextAniDirectionItem( SDRTEXTANI_LEFT ) );
				aSet.Put( SdrTextAniCountItem( 1 ) );
                aSet.Put( SdrTextAniAmountItem( (sal_Int16)GetWin()->PixelToLogic(Size(2,1)).Width()) );
				pObj->SetMergedItemSetAndBroadcast(aSet);
			}
        }
        SdrPageView* pPageView = pDrawView->GetSdrPageView();
        pDrawView->InsertObjectAtView(pObj, *pPageView);
    }
    ImpEndCreate();
}

/** SwFEShell::GetShapeBackgrd

    OD 02.09.2002 for #102450#:
    method determines background color of the page the selected drawing
    object is on and returns this color.
    If no color is found, because no drawing object is selected or ...,
    color COL_BLACK (default color on constructing object of class Color)
    is returned.

    @author OD

    @returns an object of class Color
*/
const Color SwFEShell::GetShapeBackgrd() const
{
    Color aRetColor;

    // check, if a draw view exists
    ASSERT( Imp()->GetDrawView(), "wrong usage of SwFEShell::GetShapeBackgrd - no draw view!");
    if( Imp()->GetDrawView() )
    {
        // determine list of selected objects
        const SdrMarkList* pMrkList = &Imp()->GetDrawView()->GetMarkedObjectList();
        // check, if exactly one object is selected.
        ASSERT( pMrkList->GetMarkCount() == 1, "wrong usage of SwFEShell::GetShapeBackgrd - no selected object!");
        if ( pMrkList->GetMarkCount() == 1)
        {
            // get selected object
            const SdrObject *pSdrObj = pMrkList->GetMark( 0 )->GetMarkedSdrObj();
            // check, if selected object is a shape (drawing object)
            ASSERT( !pSdrObj->ISA(SwVirtFlyDrawObj), "wrong usage of SwFEShell::GetShapeBackgrd - selected object is not a drawing object!");
            if ( !pSdrObj->ISA(SwVirtFlyDrawObj) )
            {
                // determine page frame of the frame the shape is anchored.
                const SwFrm* pAnchorFrm =
                        static_cast<SwDrawContact*>(GetUserCall(pSdrObj))->GetAnchorFrm( pSdrObj );
                ASSERT( pAnchorFrm, "inconsistent model - no anchor at shape!");
                if ( pAnchorFrm )
                {
                    const SwPageFrm* pPageFrm = pAnchorFrm->FindPageFrm();
                    ASSERT( pPageFrm, "inconsistent model - no page!");
                    if ( pPageFrm )
                    {
                        aRetColor = pPageFrm->GetDrawBackgrdColor();
                    }
                }
            }
        }
    }

    return aRetColor;
}

/** Is default horizontal text direction for selected drawing object right-to-left

    OD 09.12.2002 #103045#
    Because drawing objects only painted for each page only, the default
    horizontal text direction of a drawing object is given by the corresponding
    page property.

    @author OD

    @returns boolean, indicating, if the horizontal text direction of the
    page, the selected drawing object is on, is right-to-left.
*/
bool SwFEShell::IsShapeDefaultHoriTextDirR2L() const
{
    bool bRet = false;

    // check, if a draw view exists
    ASSERT( Imp()->GetDrawView(), "wrong usage of SwFEShell::GetShapeBackgrd - no draw view!");
    if( Imp()->GetDrawView() )
    {
        // determine list of selected objects
        const SdrMarkList* pMrkList = &Imp()->GetDrawView()->GetMarkedObjectList();
        // check, if exactly one object is selected.
        ASSERT( pMrkList->GetMarkCount() == 1, "wrong usage of SwFEShell::GetShapeBackgrd - no selected object!");
        if ( pMrkList->GetMarkCount() == 1)
        {
            // get selected object
            const SdrObject *pSdrObj = pMrkList->GetMark( 0 )->GetMarkedSdrObj();
            // check, if selected object is a shape (drawing object)
            ASSERT( !pSdrObj->ISA(SwVirtFlyDrawObj), "wrong usage of SwFEShell::GetShapeBackgrd - selected object is not a drawing object!");
            if ( !pSdrObj->ISA(SwVirtFlyDrawObj) )
            {
                // determine page frame of the frame the shape is anchored.
                const SwFrm* pAnchorFrm =
                        static_cast<SwDrawContact*>(GetUserCall(pSdrObj))->GetAnchorFrm( pSdrObj );
                ASSERT( pAnchorFrm, "inconsistent model - no anchor at shape!");
                if ( pAnchorFrm )
                {
                    const SwPageFrm* pPageFrm = pAnchorFrm->FindPageFrm();
                    ASSERT( pPageFrm, "inconsistent model - no page!");
                    if ( pPageFrm )
                    {
                        bRet = pPageFrm->IsRightToLeft() ? true : false;
                    }
                }
            }
        }
    }

    return bRet;
}

Point SwFEShell::GetRelativePagePosition(const Point& rDocPos)
{
    Point aRet(-1, -1);
    const SwFrm *pPage = GetLayout()->Lower();
    while ( pPage && !pPage->Frm().IsInside( rDocPos ) )
    {
        pPage = pPage->GetNext();
    }
    if(pPage)
    {
        aRet = rDocPos - pPage->Frm().TopLeft();
    }
    return aRet;
}
