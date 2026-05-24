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


#include <com/sun/star/uno/Sequence.hxx>
#include <com/sun/star/uno/Any.hxx>
#include <com/sun/star/uno/Any.hxx>
#include <com/sun/star/view/XRenderable.hpp>

#include <hintids.hxx>
#include <rtl/ustring.hxx>
#include <sfx2/app.hxx>
#include <sfx2/objsh.hxx>
#include <sfx2/prnmon.hxx>
#include <svl/languageoptions.hxx>
#include <editeng/paperinf.hxx>
#include <editeng/pbinitem.hxx>
#include <svx/svdview.hxx>
#include <toolkit/awt/vclxdevice.hxx>
#include <tools/debug.hxx>
#include <unotools/localedatawrapper.hxx>
#include <unotools/moduleoptions.hxx>
#include <unotools/syslocale.hxx>
#include <vcl/oldprintadaptor.hxx>

#include <unotxdoc.hxx>
#include <docsh.hxx>
#include <txtfld.hxx>
#include <fmtfld.hxx>
#include <fmtfsize.hxx>
#include <frmatr.hxx>
#include <rootfrm.hxx>
#include <pagefrm.hxx>
#include <cntfrm.hxx>
#include <doc.hxx>
#include <IDocumentUndoRedo.hxx>
#include <wdocsh.hxx>
#include <fesh.hxx>
#include <pam.hxx>
#include <viewimp.hxx>		// Imp->SetFirstVisPageInvalid()
#include <layact.hxx>
#include <ndtxt.hxx>
#include <fldbas.hxx>
#include <docfld.hxx>		// _SetGetExpFld
#include <docufld.hxx>		// PostItFld /-Type
#include <shellres.hxx>
#include <viewopt.hxx>
#include <printdata.hxx>	// SwPrintData
#include <pagedesc.hxx>
#include <poolfmt.hxx>		// for RES_POOLPAGE_JAKET
#include <mdiexp.hxx>		// Ansteuern der Statusleiste
#include <statstr.hrc>		//      -- " --
#include <ptqueue.hxx>
#include <tabfrm.hxx>
#include <txtfrm.hxx>		// MinPrtLine
#include <viscrs.hxx>		// SwShellCrsr
#include <fmtpdsc.hxx>		// SwFmtPageDesc
#include <globals.hrc>


using namespace ::com::sun::star;


SwQueuedPaint *SwPaintQueue::pQueue = 0;


void SwPaintQueue::Remove( ViewShell *pSh )
{
	SwQueuedPaint *pPt;

/******************************************************************************
 *	Methode 	:	PrtOle2()
 *	Beschreibung:
 *	Erstellt	:	PK 07.12.94
 *	Aenderung	:	MA 16. Feb. 95
 ******************************************************************************/



void ViewShell::PrtOle2( SwDoc *pDoc, const SwViewOption *pOpt, const SwPrintData& rOptions,
						 OutputDevice* pOleOut, const Rectangle& rRect )
{
	// Wir brauchen eine Shell fuer das Drucken. Entweder hat das Doc schon
	// eine, dann legen wir uns eine neue Sicht an, oder das Doc hat noch
	// keine, dann erzeugen wir die erste Sicht.
	ViewShell *pSh;
	if( pDoc->GetCurrentViewShell() )
		pSh = new ViewShell( *pDoc->GetCurrentViewShell(), 0, pOleOut,VSHELLFLAG_SHARELAYOUT );//swmod 080129
	else	//swmod 071108//swmod 071225
		pSh = new ViewShell( *pDoc, 0, pOpt, pOleOut);//swmod 080129

	{
		SET_CURR_SHELL( pSh );
		pSh->PrepareForPrint( rOptions );

		// --> FME 2005-02-10 #119474#
		// CalcPagesForPrint() should not be necessary here. The pages in the
		// visible area will be formatted in SwRootFrm::Paint().
		// Removing this gives us a performance gain during saving the
		// document because the thumbnail creation will not trigger a complete
		// formatting of the document.
		// Seiten fuers Drucken formatieren
		// pSh->CalcPagesForPrint( SHRT_MAX );
		// <--

		//#39275# jetzt will der Meyer doch ein Clipping
		pOleOut->Push( PUSH_CLIPREGION );
		pOleOut->IntersectClipRegion( aSwRect.SVRect() );
		pSh->GetLayout()->Paint( aSwRect );
//		SFX_APP()->SpoilDemoOutput( *pOleOut, rRect );
		pOleOut->Pop();

		// erst muss das CurrShell Object zerstört werden!!
	}
	delete pSh;
}

/******************************************************************************
 *	Methode 	:	IsAnyFieldInDoc()
 *	Beschreibung:	Stellt fest, ob im DocNodesArray Felder verankert sind
 *	Erstellt	:	JP 27.07.95
 *	Aenderung	:	JP 10.12.97
 ******************************************************************************/



sal_Bool ViewShell::IsAnyFieldInDoc() const
{
	const SfxPoolItem* pItem;
	sal_uInt32 nMaxItems = pDoc->GetAttrPool().GetItemCount2( RES_TXTATR_FIELD );
	for( sal_uInt32 n = 0; n < nMaxItems; ++n )
	{
		if( 0 != (pItem = pDoc->GetAttrPool().GetItem2( RES_TXTATR_FIELD, n )))
		{
			const SwFmtFld* pFmtFld = (SwFmtFld*)pItem;
			const SwTxtFld* pTxtFld = pFmtFld->GetTxtFld();
			if( pTxtFld && pTxtFld->GetTxtNode().GetNodes().IsDocNodes() )
			{
				return sal_True;
			}
		}
	}

	nMaxItems = pDoc->GetAttrPool().GetItemCount2( RES_TXTATR_INPUTFIELD );
	for( sal_uInt32 n = 0; n < nMaxItems; ++n )
	{
		if( 0 != (pItem = pDoc->GetAttrPool().GetItem2( RES_TXTATR_INPUTFIELD, n )))
		{
			const SwFmtFld* pFmtFld = (SwFmtFld*)pItem;
			const SwTxtFld* pTxtFld = pFmtFld->GetTxtFld();
			if( pTxtFld && pTxtFld->GetTxtNode().GetNodes().IsDocNodes() )
			{
				return sal_True;
			}
		}
	}

	return sal_False;
}



/******************************************************************************
 * SwDrawViewSave
 *
 * Saves some settings at the draw view
 ******************************************************************************/

SwDrawViewSave::SwDrawViewSave( SdrView* pSdrView )
	: pDV( pSdrView )
{
	if ( pDV )
	{
		sLayerNm.AssignAscii( RTL_CONSTASCII_STRINGPARAM("Controls" ) );
		bPrintControls = pDV->IsLayerPrintable( sLayerNm );
	}
}

SwDrawViewSave::~SwDrawViewSave()
{
	if ( pDV )
	{
		pDV->SetLayerPrintable( sLayerNm, bPrintControls );
	}
}


// OD 09.01.2003 #i6467# - method also called for page preview
void ViewShell::PrepareForPrint( const SwPrintData &rOptions )
{
	// Viewoptions fuer den Drucker setzen
	pOpt->SetGraphic ( sal_True == rOptions.bPrintGraphic );
	pOpt->SetTable	 ( sal_True == rOptions.bPrintTable );
	pOpt->SetDraw	 ( sal_True == rOptions.bPrintDraw );
	pOpt->SetControl ( sal_True == rOptions.bPrintControl );
	pOpt->SetPageBack( sal_True == rOptions.bPrintPageBackground );
	pOpt->SetBlackFont( sal_True == rOptions.bPrintBlackFont );

	if ( HasDrawView() )
	{
		SdrView *pDrawView = GetDrawView();
		String sLayerNm;
		sLayerNm.AssignAscii(RTL_CONSTASCII_STRINGPARAM("Controls" ));
		// OD 09.01.2003 #i6467# - consider, if view shell belongs to page preview
		if ( !IsPreView() )
		{
			pDrawView->SetLayerPrintable( sLayerNm, rOptions.bPrintControl );
		}
		else
		{
			pDrawView->SetLayerVisible( sLayerNm, rOptions.bPrintControl );
		}
	}
}

/* vim: set noet sw=4 ts=4: */
