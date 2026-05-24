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

#include <com/sun/star/text/HoriOrientation.hpp>
#include <com/sun/star/chart2/XChartDocument.hpp>
#include <hintids.hxx>

#define _ZFORLIST_DECLARE_TABLE
#include <editeng/brshitem.hxx>
#include <editeng/lrspitem.hxx>
#include <editeng/protitem.hxx>
#include <editeng/boxitem.hxx>
#include <tools/fract.hxx>
#include <fmtfsize.hxx>
#include <fmtornt.hxx>
#include <doc.hxx>
#include <cntfrm.hxx>
#include <tabfrm.hxx>
#include <frmtool.hxx>
#include <pam.hxx>
#include <swtable.hxx>
#include <ndtxt.hxx>
#include <tblsel.hxx>
#include <fldbas.hxx>
#include <swundo.hxx>
#include <rowfrm.hxx>
#include <ddefld.hxx>
#include <hints.hxx>
#include <UndoTable.hxx>
#include <cellatr.hxx>
#include <mvsave.hxx>
#include <swtblfmt.hxx>
#include <swddetbl.hxx>
#include <poolfmt.hxx>
#include <tblrwcl.hxx>
#include <unochart.hxx>
#include <boost/shared_ptr.hpp>
#include <switerator.hxx>

using namespace com::sun::star;
using namespace com::sun::star::uno;


#define COLFUZZY 20
#define ROWFUZZY 10

using namespace ::com::sun::star;

#ifndef DBG_UTIL
#define CHECK_TABLE(t)
#else
#ifdef DEBUG
#define CHECK_TABLE(t) (t).CheckConsistency();
#else
#define CHECK_TABLE(t)
#endif
#endif

typedef SwTableLine* SwTableLinePtr;
SV_DECL_PTRARR_SORT( SwSortTableLines, SwTableLinePtr, 16, 16 )
SV_IMPL_PTRARR_SORT( SwSortTableLines, SwTableLinePtr );

SV_IMPL_PTRARR( _SwShareBoxFmts, SwShareBoxFmt* )

// fuers setzen der Frame-Formate an den Boxen reicht es, das aktuelle
// im Array zu suchen. Ist es vorhanden, so gebe das neue zurueck
struct _CpyTabFrm
{
	union {
		SwTableBoxFmt *pFrmFmt;		// fuer CopyCol
		SwTwips nSize;				// fuer DelCol
	} Value;
	SwTableBoxFmt *pNewFrmFmt;

};

struct CR_SetBoxWidth
{
	SwSelBoxes aBoxes;
	SwSortTableLines aLines;
	SvUShorts aLinesWidth;
	SwShareBoxFmts aShareFmts;
	SwTableNode* pTblNd;
	SwUndoTblNdsChg* pUndo;
	SwTwips nDiff, nSide, nMaxSize, nLowerDiff;
    TblChgMode nMode;
	sal_uInt16 nTblWidth, nRemainWidth, nBoxWidth;
	sal_Bool bBigger, bLeft, bSplittBox, bAnyBoxFnd;

	CR_SetBoxWidth( sal_uInt16 eType, SwTwips nDif, SwTwips nSid, SwTwips nTblW,
					SwTwips nMax, SwTableNode* pTNd )
		: pTblNd( pTNd ),
        nDiff( nDif ), nSide( nSid ), nMaxSize( nMax ), nLowerDiff( 0 ),
		nTblWidth( (sal_uInt16)nTblW ), nRemainWidth( 0 ), nBoxWidth( 0 ),
		bSplittBox( sal_False ), bAnyBoxFnd( sal_False )
	{
		bLeft = nsTblChgWidthHeightType::WH_COL_LEFT == ( eType & 0xff ) ||
				nsTblChgWidthHeightType::WH_CELL_LEFT == ( eType & 0xff );
		bBigger = 0 != (eType & nsTblChgWidthHeightType::WH_FLAG_BIGGER );
		nMode = pTblNd->GetTable().GetTblChgMode();
	}



	void AddBoxWidth( const SwTableBox& rBox, sal_uInt16 nWidth )
	{
		SwTableLinePtr p = (SwTableLine*)rBox.GetUpper();
		sal_uInt16 nFndPos;
        for ( sal_uInt16 i = 0; i < GetTabLines().Count(); ++i )        \
        {                                                           \
            SwFrmFmt* pFmt = GetTabLines()[i]->GetFrmFmt();  \
            SwIterator<SwRowFrm,SwFmt> aIter( *pFmt );              \
            for (SwRowFrm* pFrm=aIter.First(); pFrm; pFrm=aIter.Next())\
            {                                                       \
                if ( pFrm->GetTabLine() == GetTabLines()[i] )       \
                    {                                               \
                        ASSERT( pFrm->GetUpper()->IsTabFrm(),       \
                                "Table layout does not match table structure" )       \
                    }                                               \
            }                                                       \
        }                                                           \
    }

#else

#define CHECKBOXWIDTH
#define CHECKTABLELAYOUT

#endif



sal_Bool lcl_SetSelLineHeight( SwTableLine* pLine, CR_SetLineHeight& rParam,
						 SwTwips nDist, sal_Bool bCheck );
sal_Bool lcl_SetOtherLineHeight( SwTableLine* pLine, CR_SetLineHeight& rParam,
								SwTwips nDist, sal_Bool bCheck );
sal_Bool lcl_InsDelSelLine( SwTableLine* pLine, CR_SetLineHeight& rParam,
								SwTwips nDist, sal_Bool bCheck );

typedef sal_Bool (*FN_lcl_SetLineHeight)(SwTableLine*, CR_SetLineHeight&, SwTwips, sal_Bool );


SV_DECL_VARARR_SORT( _CpyTabFrms, _CpyTabFrm, 0, 50 )
SV_IMPL_VARARR_SORT( _CpyTabFrms, _CpyTabFrm )

void lcl_DelCpyTabFrmFmts( _CpyTabFrm& rArr );

// ---------------------------------------------------------------




//-----------------------------------------------------------

void lcl_InsCol( _FndLine* pFndLn, _CpyPara& rCpyPara, sal_uInt16 nCpyCnt,
				sal_Bool bBehind )
{
	// Bug 29124: nicht nur in den Grundlines kopieren. Wenns geht, so weit
	//				runter wie moeglich.
	_FndBox* pFBox;
	if( 1 == pFndLn->GetBoxes().Count() &&
		!( pFBox = pFndLn->GetBoxes()[ 0 ] )->GetBox()->GetSttNd() )
	{
		// eine Box mit mehreren Lines, also in diese Lines einfuegen
		for( sal_uInt16 n = 0; n < pFBox->GetLines().Count(); ++n )
			lcl_InsCol( pFBox->GetLines()[ n ], rCpyPara, nCpyCnt, bBehind );
	}
	else
	{
		rCpyPara.pInsLine = pFndLn->GetLine();
        if( bBehind )
			++rCpyPara.nInsPos;

		for( sal_uInt16 n = 0; n < nCpyCnt; ++n )
		{
    SwIterator<SwRowFrm,SwFmt> aIter( *rLine.GetFrmFmt() );
    for( SwRowFrm* pFrm = aIter.First(); pFrm; pFrm = aIter.Next() )
        if( pFrm->GetTabLine() == &rLine )
            return pFrm;
    return 0;
    ASSERT( rBoxes.Count() && nCnt, "keine gueltige Box-Liste" );
	SwTableNode* pTblNd = (SwTableNode*)rBoxes[0]->GetSttNd()->FindTableNode();
	if( !pTblNd )
		return sal_False;

	sal_Bool bRes = sal_True;
    if( IsNewModel() )
        bRes = NewInsertCol( pDoc, rBoxes, nCnt, bBehind );






sal_Bool SwTable::DeleteSel(
    SwDoc*     pDoc
    ,
    const SwSelBoxes& rBoxes,
    const SwSelBoxes* pMerged, SwUndo* pUndo,
	const sal_Bool bDelMakeFrms, const sal_Bool bCorrBorder )
{
    ASSERT( pDoc, "No doc?" );
    SwTableNode* pTblNd = 0;
    if( rBoxes.Count() )
    {
        pTblNd = (SwTableNode*)rBoxes[0]->GetSttNd()->FindTableNode();
        if( !pTblNd )
            return sal_False;
    }

	SetHTMLTableLayout( 0 ); 	// MIB 9.7.97: HTML-Layout loeschen

	//Lines fuer das Layout-Update herausuchen.
	_FndBox aFndBox( 0, 0 );
	if ( bDelMakeFrms )
	{
        if( pMerged && pMerged->Count() )
            aFndBox.SetTableLines( *pMerged, *this );
        sal_uInt16 nIdx = rBoxes.Count() - 1 - n;

        // first adapt the data-sequence for chart if necessary
        // (needed to move the implementation cursor properly to it's new
        // position which can't be done properly if the cell is already gone)
        if (pPCD && pTblNd)
            pPCD->DeleteBox( &pTblNd->GetTable(), *rBoxes[nIdx] );

        // ... then delete the boxes
        _DeleteBox( *this, rBoxes[nIdx], pUndo, sal_True, bCorrBorder, &aShareFmts );
    }

	// dann raeume die Struktur aller Lines auf
	GCLines();

	if( bDelMakeFrms && aFndBox.AreLinesToRestore( *this ) )
		aFndBox.MakeFrms( *this );

    // TL_CHART2: now inform chart that sth has changed
    pDoc->UpdateCharts( GetFrmFmt()->GetName() );

    CHECKTABLELAYOUT
    CHECK_TABLE( *this )

	return sal_True;
}


// ---------------------------------------------------------------

sal_Bool SwTable::OldSplitRow( SwDoc* pDoc, const SwSelBoxes& rBoxes, sal_uInt16 nCnt,
                        sal_Bool bSameHeight )
{
	ASSERT( pDoc && rBoxes.Count() && nCnt, "keine gueltigen Werte" );
	SwTableNode* pTblNd = (SwTableNode*)rBoxes[0]->GetSttNd()->FindTableNode();
	if( !pTblNd )
		return sal_False;

	// TL_CHART2: splitting/merging of a number of cells or rows will usually make
	// the table to complex to be handled with chart.
    // Thus we tell the charts to use their own data provider and forget about this table
    pDoc->CreateChartInternalDataProviders( this );

	SetHTMLTableLayout( 0 ); 	// MIB 9.7.97: HTML-Layout loeschen

    // If the rows should get the same (min) height, we first have
    // to store the old row heights before deleting the frames
    long* pRowHeights = 0;
    if ( bSameHeight )
    {
        pRowHeights = new long[ rBoxes.Count() ];
        for( sal_uInt16 n = 0; n < rBoxes.Count(); ++n )
        {
            SwTableBox* pSelBox = *( rBoxes.GetData() + n );
            const SwRowFrm* pRow = GetRowFrm( *pSelBox->GetUpper() );
            ASSERT( pRow, "wo ist der Frm von der SwTableLine?" )
            SWRECTFN( pRow )
            pRowHeights[ n ] = (pRow->Frm().*fnRect->fnGetHeight)();
        }
    }

	//Lines fuer das Layout-Update herausuchen.
	_FndBox aFndBox( 0, 0 );
	aFndBox.SetTableLines( rBoxes, *this );
	aFndBox.DelFrms( *this );

    for( sal_uInt16 n = 0; n < rBoxes.Count(); ++n )
	{
		SwTableBox* pSelBox = *( rBoxes.GetData() + n );
		ASSERT( pSelBox, "Box steht nicht in der Tabelle" );

		// dann fuege in die Box nCnt neue Zeilen ein
		SwTableLine* pInsLine = pSelBox->GetUpper();
		SwTableBoxFmt* pFrmFmt = (SwTableBoxFmt*)pSelBox->GetFrmFmt();

		// Hoehe der Line beachten, gegebenenfalls neu setzen
        SwFmtFrmSize aFSz( pInsLine->GetFrmFmt()->GetFrmSize() );
        if ( bSameHeight && ATT_VAR_SIZE == aFSz.GetHeightSizeType() )
            aFSz.SetHeightSizeType( ATT_MIN_SIZE );

        sal_Bool bChgLineSz = 0 != aFSz.GetHeight() || bSameHeight;
		// in Boxen mit Lines darf es nur noch Size/Fillorder geben
		pFrmFmt = (SwTableBoxFmt*)pNewBox->ClaimFrmFmt();
        pFrmFmt->ResetFmtAttr( RES_LR_SPACE, RES_FRMATR_END - 1 );
        pFrmFmt->ResetFmtAttr( RES_BOXATR_BEGIN, RES_BOXATR_END - 1 );
	}

    delete[] pRowHeights;

	GCLines();

    aFndBox.MakeFrms( *this );

	CHECKBOXWIDTH
    CHECKTABLELAYOUT
    return sal_True;
}

sal_Bool SwTable::SplitCol( SwDoc* pDoc, const SwSelBoxes& rBoxes, sal_uInt16 nCnt )
{
	ASSERT( pDoc && rBoxes.Count() && nCnt, "keine gueltigen Werte" );
	SwTableNode* pTblNd = (SwTableNode*)rBoxes[0]->GetSttNd()->FindTableNode();
	if( !pTblNd )
		return sal_False;

	// TL_CHART2: splitting/merging of a number of cells or rows will usually make
	// the table to complex to be handled with chart.
    // Thus we tell the charts to use their own data provider and forget about this table
    pDoc->CreateChartInternalDataProviders( this );

	SetHTMLTableLayout( 0 ); 	// MIB 9.7.97: HTML-Layout loeschen
    SwSelBoxes aSelBoxes;
    aSelBoxes.Insert(rBoxes.GetData(), rBoxes.Count());
    ExpandSelection( aSelBoxes );

	//Lines fuer das Layout-Update herausuchen.
	_FndBox aFndBox( 0, 0 );
	aFndBox.SetTableLines( aSelBoxes, *this );
	aFndBox.DelFrms( *this );

	_CpyTabFrms aFrmArr;
	SvPtrarr aLastBoxArr;
	sal_uInt16 nFndPos;
	for( sal_uInt16 n = 0; n < aSelBoxes.Count(); ++n )
	{
		SwTableBox* pSelBox = *( aSelBoxes.GetData() + n );
		ASSERT( pSelBox, "Box steht nicht in der Tabelle" );

        // We don't want to split small table cells into very very small cells
        if( pSelBox->GetFrmFmt()->GetFrmSize().GetWidth()/( nCnt + 1 ) < 10 )
            continue;

		// dann teile die Box nCnt in nCnt Boxen
		SwTableLine* pInsLine = pSelBox->GetUpper();
		sal_uInt16 nBoxPos = pInsLine->GetTabBoxes().C40_GETPOS( SwTableBox, pSelBox );

		// suche das FrmFmt im Array aller Frame-Formate
		SwTableBoxFmt* pLastBoxFmt;
		_CpyTabFrm aFindFrm( (SwTableBoxFmt*)pSelBox->GetFrmFmt() );
		if( !aFrmArr.Seek_Entry( aFindFrm, &nFndPos ))
		{
			// aender das FrmFmt
			aFindFrm.pNewFrmFmt = (SwTableBoxFmt*)pSelBox->ClaimFrmFmt();
			SwTwips nBoxSz = aFindFrm.pNewFrmFmt->GetFrmSize().GetWidth();
			SwTwips nNewBoxSz = nBoxSz / ( nCnt + 1 );
            aFindFrm.pNewFrmFmt->SetFmtAttr( SwFmtFrmSize( ATT_VAR_SIZE,
														nNewBoxSz, 0 ) );
			aFrmArr.Insert( aFindFrm );

			pLastBoxFmt = aFindFrm.pNewFrmFmt;
			if( nBoxSz != ( nNewBoxSz * (nCnt + 1)))
			{
				// es bleibt ein Rest, also muss fuer die letzte Box ein
				// eigenes Format definiert werden
				pLastBoxFmt = new SwTableBoxFmt( *aFindFrm.pNewFrmFmt );
                pLastBoxFmt->SetFmtAttr( SwFmtFrmSize( ATT_VAR_SIZE,
								nBoxSz - ( nNewBoxSz * nCnt ), 0 ) );
			}
			void* p = pLastBoxFmt;
			aLastBoxArr.Insert( p, nFndPos );
		}
		else
		{
			aFindFrm = aFrmArr[ nFndPos ];
			pSelBox->ChgFrmFmt( (SwTableBoxFmt*)aFindFrm.pNewFrmFmt );
			pLastBoxFmt = (SwTableBoxFmt*)aLastBoxArr[ nFndPos ];
		}

		// dann fuege mal an der Position die neuen Boxen ein
		for( sal_uInt16 i = 1; i < nCnt; ++i )
			::_InsTblBox( pDoc, pTblNd, pInsLine, aFindFrm.pNewFrmFmt,
						pSelBox, nBoxPos + i );	// dahinter einfuegen

	}

	//Layout updaten
	aFndBox.MakeFrms( *this );

	CHECKBOXWIDTH
    CHECKTABLELAYOUT
	return sal_True;
}

// ---------------------------------------------------------------

/*
	----------------------- >> MERGE << ------------------------
	 Algorithmus:
		ist in der _FndBox nur eine Line angegeben, nehme die Line
		und teste die Anzahl der Boxen
		- ist mehr als 1 Box angegeben, so wird auf Boxenebene zusammen-
			gefasst, d.H. die neue Box wird so Breit wie die alten.
			- Alle Lines die ueber/unter dem Bereich liegen werden in die
			Box als Line + Box mit Lines eingefuegt
			- Alle Lines die vor/hinter dem Bereich liegen werden in
			die Boxen Left/Right eingetragen

	----------------------- >> MERGE << ------------------------
*/

void lcl_CpyLines( sal_uInt16 nStt, sal_uInt16 nEnd,
								SwTableLines& rLines,
								SwTableBox* pInsBox,
								sal_uInt16 nPos = USHRT_MAX )
{
	for( sal_uInt16 n = nStt; n < nEnd; ++n )
		rBoxes[n]->SetUpper( pInsLine );
	if( USHRT_MAX == nPos )
		nPos = pInsLine->GetTabBoxes().Count();
	pInsLine->GetTabBoxes().Insert( &rBoxes, nPos, nStt, nEnd );
	rBoxes.Remove( nStt, nEnd - nStt );
}

void lcl_CalcWidth( SwTableBox* pBox )
{
    ASSERT( rBoxes.Count() && pMergeBox, "keine gueltigen Werte" );
	SwTableNode* pTblNd = (SwTableNode*)rBoxes[0]->GetSttNd()->FindTableNode();
	if( !pTblNd )
		return sal_False;

	// suche alle Boxen / Lines
	_FndBox aFndBox( 0, 0 );
	{
		_FndPara aPara( rBoxes, &aFndBox );
		GetTabLines().ForEach( &_FndLineCopyCol, &aPara );
	}
	if( !aFndBox.GetLines().Count() )
		return sal_False;

	// TL_CHART2: splitting/merging of a number of cells or rows will usually make
	// the table to complex to be handled with chart.
    // Thus we tell the charts to use their own data provider and forget about this table
    pDoc->CreateChartInternalDataProviders( this );

	SetHTMLTableLayout( 0 ); 	// MIB 9.7.97: HTML-Layout loeschen

	if( pUndo )
		pUndo->SetSelBoxes( rBoxes );

	//Lines fuer das Layout-Update herausuchen.
	aFndBox.SetTableLines( *this );
	aFndBox.DelFrms( *this );

	_FndBox* pFndBox = &aFndBox;
	while( 1 == pFndBox->GetLines().Count() &&
			1 == pFndBox->GetLines()[0]->GetBoxes().Count() )
		pFndBox = pFndBox->GetLines()[0]->GetBoxes()[0];

	SwTableLine* pInsLine = new SwTableLine(
				(SwTableLineFmt*)pFndBox->GetLines()[0]->GetLine()->GetFrmFmt(), 0,
				!pFndBox->GetUpper() ? 0 : pFndBox->GetBox() );
    pInsLine->ClaimFrmFmt()->ResetFmtAttr( RES_FRM_SIZE );

	// trage die neue Line ein
	SwTableLines* pLines =  pFndBox->GetUpper() ?
				  &pFndBox->GetBox()->GetTabLines() :  &GetTabLines();

	SwTableLine* pNewLine = pFndBox->GetLines()[0]->GetLine();
	sal_uInt16 nInsPos = pLines->C40_GETPOS( SwTableLine, pNewLine );
	pLines->C40_INSERT( SwTableLine, pInsLine, nInsPos );

	SwTableBox* pLeftBox = new SwTableBox( (SwTableBoxFmt*)pMergeBox->GetFrmFmt(), 0, pInsLine );
	SwTableBox* pRightBox = new SwTableBox( (SwTableBoxFmt*)pMergeBox->GetFrmFmt(), 0, pInsLine );
	pMergeBox->SetUpper( pInsLine );
	pInsLine->GetTabBoxes().C40_INSERT( SwTableBox, pLeftBox, 0 );
	pLeftBox->ClaimFrmFmt();
	pInsLine->GetTabBoxes().C40_INSERT( SwTableBox, pMergeBox, 1 );
	pInsLine->GetTabBoxes().C40_INSERT( SwTableBox, pRightBox, 2 );
	pRightBox->ClaimFrmFmt();

	// in diese kommen alle Lines, die ueber dem selektierten Bereich stehen
	// Sie bilden also eine Upper/Lower Line
	_InsULPara aPara( pTblNd, sal_True, sal_True, pLeftBox, pMergeBox, pRightBox, pInsLine );

	// move die oben/unten ueberhaengenden Lines vom selektierten Bereich
	pFndBox->GetLines()[0]->GetBoxes().ForEach( &lcl_Merge_MoveBox,
												&aPara );
	aPara.SetLower( pInsLine );
	sal_uInt16 nEnd = pFndBox->GetLines().Count()-1;
	pFndBox->GetLines()[nEnd]->GetBoxes().ForEach( &lcl_Merge_MoveBox,
													&aPara );

	// move die links/rechts hereinreichenden Boxen vom selektierten Bereich
	aPara.SetLeft( pLeftBox );

	DeleteSel( pDoc, rBoxes, 0, 0, sal_False, sal_False );

	// dann raeume die Struktur dieser Line noch mal auf:
	// generell alle Aufraeumen
	GCLines();

	GetTabLines()[0]->GetTabBoxes().ForEach( &lcl_BoxSetHeadCondColl, 0 );

	aFndBox.MakeFrms( *this );

	CHECKBOXWIDTH
    CHECKTABLELAYOUT

	return sal_True;
}

// ---------------------------------------------------------------

void lcl_CheckRowSpan( SwTable &rTbl )
{
    sal_uInt16 nLineCount = rTbl.GetTabLines().Count();
    sal_uInt16 nMaxSpan = nLineCount;
    long nMinSpan = 1;
    while( nMaxSpan )
    {
        SwTableLine* pLine = rTbl.GetTabLines()[ nLineCount - nMaxSpan ];
        for( sal_uInt16 nBox = 0; nBox < pLine->GetTabBoxes().Count(); ++nBox )
        {
            SwTableBox* pBox = pLine->GetTabBoxes()[nBox];
            long nRowSpan = pBox->getRowSpan();
            if( nRowSpan > nMaxSpan )
                pBox->setRowSpan( nMaxSpan );
            else if( nRowSpan < nMinSpan )
                pBox->setRowSpan( nMinSpan > 0 ? nMaxSpan : nMinSpan );
        }
        --nMaxSpan;
        nMinSpan = -nMaxSpan;
    }
}

sal_uInt16 lcl_GetBoxOffset( const _FndBox& rBox )
{
	// suche die erste Box
	const _FndBox* pFirstBox = &rBox;
	while( pFirstBox->GetLines().Count() )
		pFirstBox = pFirstBox->GetLines()[ 0 ]->GetBoxes()[ 0 ];

	sal_uInt16 nRet = 0;
	// dann ueber die Lines nach oben die Position bestimmen
	const SwTableBox* pBox = pFirstBox->GetBox();
	do {
		const SwTableBoxes& rBoxes = pBox->GetUpper()->GetTabBoxes();
		const SwTableBox* pCmp;
		for( sal_uInt16 n = 0; pBox != ( pCmp = rBoxes[ n ] ); ++n )
			nRet = nRet + (sal_uInt16) pCmp->GetFrmFmt()->GetFrmSize().GetWidth();
		pBox = pBox->GetUpper()->GetUpper();
	} while( pBox );
	return nRet;
}

sal_uInt16 lcl_GetLineWidth( const _FndLine& rLine )
{
	sal_uInt16 nRet = 0;
	for( sal_uInt16 n = rLine.GetBoxes().Count(); n; )
		nRet = nRet + (sal_uInt16)rLine.GetBoxes()[ --n ]->GetBox()->GetFrmFmt()
						->GetFrmSize().GetWidth();
	return nRet;
}

void lcl_CalcNewWidths( const _FndLines& rFndLines, _CpyPara& rPara )
{
    rPara.pWidths.reset();
    sal_uInt16 nLineCount = rFndLines.Count();
    if( nLineCount )
    {
        rPara.pWidths = boost::shared_ptr< std::vector< std::vector< sal_uLong > > >
                        ( new std::vector< std::vector< sal_uLong > >( nLineCount ));
        // First we collect information about the left/right borders of all
        // selected cells
        for( sal_uInt16 nLine = 0; nLine < nLineCount; ++nLine )
        {
            std::vector< sal_uLong > &rWidth = (*rPara.pWidths.get())[ nLine ];
            const _FndLine *pFndLine = rFndLines[ nLine ];
            if( pFndLine && pFndLine->GetBoxes().Count() )
            {
                const SwTableLine *pLine = pFndLine->GetLine();
                if( pLine && pLine->GetTabBoxes().Count() )
                {
                    sal_uInt16 nBoxCount = pLine->GetTabBoxes().Count();
                    sal_uLong nPos = 0;
                    // The first selected box...
                    const SwTableBox *pSel = pFndLine->GetBoxes()[0]->GetBox();
                    sal_uInt16 nBox = 0;
                    // Sum up the width of all boxes before the first selected box
                    while( nBox < nBoxCount )
                    {
                        SwTableBox* pBox = pLine->GetTabBoxes()[nBox++];
                        if( pBox != pSel )
                            nPos += pBox->GetFrmFmt()->GetFrmSize().GetWidth();
                        else
                            break;
                    }
                    // nPos is now the left border of the first selected box
                    if( rPara.nMinLeft > nPos )
                        rPara.nMinLeft = nPos;
                    nBoxCount = pFndLine->GetBoxes().Count();
                    rWidth = std::vector< sal_uLong >( nBoxCount+2 );
                    rWidth[ 0 ] = nPos;
                    // Add now the widths of all selected boxes and store
                    // the positions in the vector
                    for( nBox = 0; nBox < nBoxCount; )
                    {
                        nPos += pFndLine->GetBoxes()[nBox]
						    ->GetBox()->GetFrmFmt()->GetFrmSize().GetWidth();
                        rWidth[ ++nBox ] = nPos;
                    }
                    // nPos: The right border of the last selected box
                    if( rPara.nMaxRight < nPos )
                        rPara.nMaxRight = nPos;
                    if( nPos <= rWidth[ 0 ] )
                        rWidth.clear();
                }
            }
        }
    }
    // Second step: calculate the new widths for the copied cells
    sal_uLong nSelSize = rPara.nMaxRight - rPara.nMinLeft;
    if( nSelSize )
    {
        for( sal_uInt16 nLine = 0; nLine < nLineCount; ++nLine )
        {
            std::vector< sal_uLong > &rWidth = (*rPara.pWidths.get())[ nLine ];
            sal_uInt16 nCount = (sal_uInt16)rWidth.size();
            if( nCount > 2 )
            {
                rWidth[ nCount - 1 ] = rPara.nMaxRight;
                sal_uLong nLastPos = 0;
                for( sal_uInt16 nBox = 0; nBox < nCount; ++nBox )
                {
                    sal_uInt64 nNextPos = rWidth[ nBox ];
                    nNextPos -= rPara.nMinLeft;
                    nNextPos *= rPara.nNewSize;
                    nNextPos /= nSelSize;
                    rWidth[ nBox ] = (sal_uLong)(nNextPos - nLastPos);
                    nLastPos = (sal_uLong)nNextPos;
                }
	// suche alle Boxen / Lines
	SwSelBoxes aSelBoxes;
	SwTableBox* pBox = GetTabSortBoxes()[ 0 ];
    pBox = GetTblBox( pBox->GetSttNd()->StartOfSectionNode()->GetIndex() + 1 );
	SelLineFromBox( pBox, aSelBoxes, sal_True );

	_FndBox aFndBox( 0, 0 );
	{
		_FndPara aPara( aSelBoxes, &aFndBox );
		((SwTableLines&)GetTabLines()).ForEach( &_FndLineCopyCol, &aPara );
	}
	if( !aFndBox.GetLines().Count() )
		return sal_False;

	{
		// Tabellen-Formeln in die relative Darstellung umwandeln
		SwTableFmlUpdate aMsgHnt( this );
		aMsgHnt.eFlags = TBL_RELBOXNAME;
		GetFrmFmt()->GetDoc()->UpdateTblFlds( &aMsgHnt );
	}

	_CpyTabFrms aCpyFmt;
	_CpyPara aPara( &rTblNd, 1, aCpyFmt, sal_True );
	aPara.nNewSize = aPara.nOldSize = rTblNd.GetTable().GetFrmFmt()->GetFrmSize().GetWidth();
	// dann kopiere mal
    if( IsNewModel() )
        lcl_CalcNewWidths( aFndBox.GetLines(), aPara );
	aFndBox.GetLines().ForEach( &lcl_CopyLineToDoc, &aPara );
    if( rTblNd.GetTable().IsNewModel() )
    {   // The copied line must not contain any row span attributes > 1
        SwTableLine* pLine = rTblNd.GetTable().GetTabLines()[0];
        sal_uInt16 nColCount = pLine->GetTabBoxes().Count();
        ASSERT( nColCount, "Empty Table Line" )
        for( sal_uInt16 nCurrCol = 0; nCurrCol < nColCount; ++nCurrCol )
        {
            SwTableBox* pTableBox = pLine->GetTabBoxes()[nCurrCol];
            ASSERT( pTableBox, "Missing Table Box" );
            pTableBox->setRowSpan( 1 );
        }
    }

	return sal_True;
}


// suche ab dieser Line nach der naechsten Box mit Inhalt
SwTableBox* SwTableBox::FindNextBox( const SwTable& rTbl,
						 const SwTableBox* pSrchBox, sal_Bool bOvrTblLns ) const
{
	if( !pSrchBox  && !GetTabLines().Count() )
		return (SwTableBox*)this;
	return GetUpper()->FindNextBox( rTbl, pSrchBox ? pSrchBox : this,
										bOvrTblLns );

}




sal_Bool lcl_LineSetHeadCondColl( const SwTableLine*& rpLine, void* )
{
	((SwTableLine*)rpLine)->GetTabBoxes().ForEach( &lcl_BoxSetHeadCondColl, 0 );
	return sal_True;
}

/* */


sal_Bool lcl_SetSelBoxWidth( SwTableLine* pLine, CR_SetBoxWidth& rParam,
						 SwTwips nDist, sal_Bool bCheck )
{
	SwTableBoxes& rBoxes = pLine->GetTabBoxes();
	for( sal_uInt16 n = 0; n < rBoxes.Count(); ++n )
	{
		SwTableBox* pBox = rBoxes[ n ];
		SwFrmFmt* pFmt = pBox->GetFrmFmt();
		const SwFmtFrmSize& rSz = pFmt->GetFrmSize();
		SwTwips nWidth = rSz.GetWidth();
        sal_Bool bGreaterBox = sal_False;

		if( bCheck )
		{
			for( sal_uInt16 i = 0; i < pBox->GetTabLines().Count(); ++i )
				if( !::lcl_SetSelBoxWidth( pBox->GetTabLines()[ i ], rParam,
											nDist, sal_True ))
					return sal_False;

            // dann noch mal alle "ContentBoxen" sammeln
            if( ( 0 != ( bGreaterBox = TBLFIX_CHGABS != rParam.nMode && ( nDist + ( rParam.bLeft ? 0 : nWidth ) ) >= rParam.nSide)) ||
                ( !rParam.bBigger && ( Abs( nDist + (( rParam.nMode && rParam.bLeft ) ? 0 : nWidth ) - rParam.nSide ) < COLFUZZY ) ) )
            {
				rParam.bAnyBoxFnd = sal_True;
				SwTwips nLowerDiff;
				if( bGreaterBox && TBLFIX_CHGPROP == rParam.nMode )
				{
					// die "anderen Boxen" wurden angepasst,
					// also sich um diesen Betrag aendern
					nLowerDiff = (nDist + ( rParam.bLeft ? 0 : nWidth ) ) - rParam.nSide;
					nLowerDiff *= rParam.nDiff;
					nLowerDiff /= rParam.nMaxSize;
					nLowerDiff = rParam.nDiff - nLowerDiff;
				}
				else
					nLowerDiff = rParam.nDiff;

				if( nWidth < nLowerDiff || nWidth - nLowerDiff < MINLAY )
					return sal_False;
			}
		}
		else
		{
			SwTwips nLowerDiff = 0, nOldLower = rParam.nLowerDiff;
			for( sal_uInt16 i = 0; i < pBox->GetTabLines().Count(); ++i )
			{
				rParam.nLowerDiff = 0;
				lcl_SetSelBoxWidth( pBox->GetTabLines()[ i ], rParam, nDist, sal_False );

				if( nLowerDiff < rParam.nLowerDiff )
					nLowerDiff = rParam.nLowerDiff;
			}
			rParam.nLowerDiff = nOldLower;


			if( nLowerDiff ||
                 ( 0 != ( bGreaterBox = !nOldLower && TBLFIX_CHGABS != rParam.nMode &&
                    ( nDist + ( rParam.bLeft ? 0 : nWidth ) ) >= rParam.nSide)) ||
                ( Abs( nDist + ( (rParam.nMode && rParam.bLeft) ? 0 : nWidth )
                            - rParam.nSide ) < COLFUZZY ))
			{
				// in dieser Spalte ist der Cursor - also verkleinern / vergroessern
				SwFmtFrmSize aNew( rSz );

				if( !nLowerDiff )
				{
					if( bGreaterBox && TBLFIX_CHGPROP == rParam.nMode )
					{
						// die "anderen Boxen" wurden angepasst,
						// also sich um diesen Betrag aendern
						nLowerDiff = (nDist + ( rParam.bLeft ? 0 : nWidth ) ) - rParam.nSide;
						nLowerDiff *= rParam.nDiff;
						nLowerDiff /= rParam.nMaxSize;
						nLowerDiff = rParam.nDiff - nLowerDiff;
					}
					else
						nLowerDiff = rParam.nDiff;
				}

				rParam.nLowerDiff += nLowerDiff;

				if( rParam.bBigger )
					aNew.SetWidth( nWidth + nLowerDiff );
				else
					aNew.SetWidth( nWidth - nLowerDiff );
				rParam.aShareFmts.SetSize( *pBox, aNew );
				break;
			}
		}

		if( rParam.bLeft && rParam.nMode && nDist >= rParam.nSide )
			break;

		nDist += nWidth;

		// wenns groesser wird, dann wars das
		if( ( TBLFIX_CHGABS == rParam.nMode || !rParam.bLeft ) &&
				nDist >= rParam.nSide )
			break;
	}
	return sal_True;
}

sal_Bool lcl_SetOtherBoxWidth( SwTableLine* pLine, CR_SetBoxWidth& rParam,
								SwTwips nDist, sal_Bool bCheck )
{
	SwTableBoxes& rBoxes = pLine->GetTabBoxes();
	for( sal_uInt16 n = 0; n < rBoxes.Count(); ++n )
	{
		SwTableBox* pBox = rBoxes[ n ];
		SwFrmFmt* pFmt = pBox->GetFrmFmt();
		const SwFmtFrmSize& rSz = pFmt->GetFrmSize();
		SwTwips nWidth = rSz.GetWidth();

		if( bCheck )
		{
			for( sal_uInt16 i = 0; i < pBox->GetTabLines().Count(); ++i )
				if( !::lcl_SetOtherBoxWidth( pBox->GetTabLines()[ i ],
													rParam, nDist, sal_True ))
					return sal_False;

			if( rParam.bBigger && ( TBLFIX_CHGABS == rParam.nMode
					? Abs( nDist - rParam.nSide ) < COLFUZZY
					: ( rParam.bLeft ? nDist < rParam.nSide - COLFUZZY
									 : nDist >= rParam.nSide - COLFUZZY )) )
			{
				rParam.bAnyBoxFnd = sal_True;
				SwTwips nDiff;
				if( TBLFIX_CHGPROP == rParam.nMode )		// Tabelle fix, proport.
				{
					// relativ berechnen
					nDiff = nWidth;
					nDiff *= rParam.nDiff;
					nDiff /= rParam.nMaxSize;
				}
				else
					nDiff = rParam.nDiff;

				if( nWidth < nDiff || nWidth - nDiff < MINLAY )
					return sal_False;
			}
		}
		else
		{
			SwTwips nLowerDiff = 0, nOldLower = rParam.nLowerDiff;
			for( sal_uInt16 i = 0; i < pBox->GetTabLines().Count(); ++i )
			{
				rParam.nLowerDiff = 0;
				lcl_SetOtherBoxWidth( pBox->GetTabLines()[ i ], rParam,
											nDist, sal_False );

				if( nLowerDiff < rParam.nLowerDiff )
					nLowerDiff = rParam.nLowerDiff;
			}
			rParam.nLowerDiff = nOldLower;

			if( nLowerDiff ||
				( TBLFIX_CHGABS == rParam.nMode
						? Abs( nDist - rParam.nSide ) < COLFUZZY
						: ( rParam.bLeft ? nDist < rParam.nSide - COLFUZZY
										 : nDist >= rParam.nSide - COLFUZZY)
				 ) )
			{
				SwFmtFrmSize aNew( rSz );

				if( !nLowerDiff )
				{
					if( TBLFIX_CHGPROP == rParam.nMode )		// Tabelle fix, proport.
					{
						// relativ berechnen
						nLowerDiff = nWidth;
						nLowerDiff *= rParam.nDiff;
						nLowerDiff /= rParam.nMaxSize;
					}
					else
						nLowerDiff = rParam.nDiff;
				}

				rParam.nLowerDiff += nLowerDiff;

				if( rParam.bBigger )
					aNew.SetWidth( nWidth - nLowerDiff );
				else
					aNew.SetWidth( nWidth + nLowerDiff );

				rParam.aShareFmts.SetSize( *pBox, aNew );
			}
		}

		nDist += nWidth;
		if( ( TBLFIX_CHGABS == rParam.nMode || rParam.bLeft ) &&
			nDist > rParam.nSide )
			break;
	}
	return sal_True;
}

/* */

sal_Bool lcl_InsSelBox( SwTableLine* pLine, CR_SetBoxWidth& rParam,
							SwTwips nDist, sal_Bool bCheck )
{
	SwTableBoxes& rBoxes = pLine->GetTabBoxes();
	sal_uInt16 n, nCmp;
	for( n = 0; n < rBoxes.Count(); ++n )
	{
		SwTableBox* pBox = rBoxes[ n ];
		SwTableBoxFmt* pFmt = (SwTableBoxFmt*)pBox->GetFrmFmt();
		const SwFmtFrmSize& rSz = pFmt->GetFrmSize();
		SwTwips nWidth = rSz.GetWidth();

		if( bCheck )
		{
			for( sal_uInt16 i = 0; i < pBox->GetTabLines().Count(); ++i )
				if( !::lcl_InsSelBox( pBox->GetTabLines()[ i ], rParam,
											nDist, sal_True ))
					return sal_False;

			// dann noch mal alle "ContentBoxen" sammeln
			if( Abs( nDist + ( rParam.bLeft ? 0 : nWidth )
					- rParam.nSide ) < COLFUZZY )
				nCmp = 1;
			else if( nDist + ( rParam.bLeft ? 0 : nWidth/2 ) > rParam.nSide )
				nCmp = 2;
			else
				nCmp = 0;

			if( nCmp )
			{
				rParam.bAnyBoxFnd = sal_True;
				if( pFmt->GetProtect().IsCntntProtected() )
					return sal_False;

				if( rParam.bSplittBox &&
					nWidth - rParam.nDiff <= COLFUZZY +
						( 567 / 2 /* min. 0,5 cm Platz lassen*/) )
					return sal_False;

				if( pBox->GetSttNd() )
					rParam.aBoxes.Insert( pBox );

				break;
			}
		}
		else
		{
			SwTwips nLowerDiff = 0, nOldLower = rParam.nLowerDiff;
			for( sal_uInt16 i = 0; i < pBox->GetTabLines().Count(); ++i )
			{
				rParam.nLowerDiff = 0;
				lcl_InsSelBox( pBox->GetTabLines()[ i ], rParam, nDist, sal_False );

				if( nLowerDiff < rParam.nLowerDiff )
					nLowerDiff = rParam.nLowerDiff;
			}
			rParam.nLowerDiff = nOldLower;

			if( nLowerDiff )
				nCmp = 1;
			else if( Abs( nDist + ( rParam.bLeft ? 0 : nWidth )
								- rParam.nSide ) < COLFUZZY )
				nCmp = 2;
			else if( nDist + nWidth / 2 > rParam.nSide )
				nCmp = 3;
			else
				nCmp = 0;

			if( nCmp )
			{
				// in dieser Spalte ist der Cursor - also verkleinern / vergroessern
				if( 1 == nCmp )
				{
					if( !rParam.bSplittBox )
					{
					ASSERT( pBox->GetSttNd(), "Das muss eine EndBox sein!");

					if( !rParam.bLeft && 3 != nCmp )
						++n;
				}

				rParam.nLowerDiff = rParam.nDiff;
				break;
			}
		}

		if( rParam.bLeft && rParam.nMode && nDist >= rParam.nSide )
			break;

		nDist += nWidth;
	}
	return sal_True;
}

sal_Bool lcl_InsOtherBox( SwTableLine* pLine, CR_SetBoxWidth& rParam,
								SwTwips nDist, sal_Bool bCheck )
{
	// Sonderfall: kein Platz in den anderen Boxen aber in der Zelle
	if( rParam.bSplittBox )
		return sal_True;

	SwTableBoxes& rBoxes = pLine->GetTabBoxes();
	sal_uInt16 n;

	// Tabelle fix, proport.
	if( !rParam.nRemainWidth && TBLFIX_CHGPROP == rParam.nMode )
	{
		// dann die richtige Breite suchen, auf die sich die relative
		// Breitenanpassung bezieht.
		SwTwips nTmpDist = nDist;
		for( n = 0; n < rBoxes.Count(); ++n )
		{
			SwTwips nWidth = rBoxes[ n ]->GetFrmFmt()->GetFrmSize().GetWidth();
			if( (nTmpDist + nWidth / 2 ) > rParam.nSide )
			{
				rParam.nRemainWidth = rParam.bLeft
										? sal_uInt16(nTmpDist)
										: sal_uInt16(rParam.nTblWidth - nTmpDist);
				break;
			}
			nTmpDist += nWidth;
		}
	}

	return sal_True;
}


// das Ergebnis des Positions Vergleiches
//	POS_BEFORE,				// Box liegt davor
//	POS_BEHIND,				// Box liegt dahinter
//	POS_INSIDE,				// Box liegt vollstaendig in Start/End
//	POS_OUTSIDE,			// Box ueberlappt Start/End vollstaendig
//	POS_EQUAL,				// Box und Start/End sind gleich
//	POS_OVERLAP_BEFORE,		// Box ueberlappt den Start
//	POS_OVERLAP_BEHIND 		// Box ueberlappt das Ende







/* */


#if defined(DBG_UTIL) || defined( JP_DEBUG )

void _CheckBoxWidth( const SwTableLine& rLine, SwTwips nSize )
{

	if( Abs( nAktSize - nSize ) > ( COLFUZZY * rBoxes.Count() ) )
	{
		DBG_ERROR( "Boxen der Line zu klein/gross" );
#if defined( WNT ) && defined( JP_DEBUG )
		__asm int 3;
#endif
	}
}

#endif

_FndBox* lcl_SaveInsDelData( CR_SetBoxWidth& rParam, SwUndo** ppUndo,
								SwTableSortBoxes& rTmpLst, SwTwips nDistStt )
{
	// suche alle Boxen / Lines
	SwTable& rTbl = rParam.pTblNd->GetTable();

	if( !rParam.aBoxes.Count() )
	{
		// erstmal die Boxen besorgen !
		if( rParam.bBigger )
			for( sal_uInt16 n = 0; n < rTbl.GetTabLines().Count(); ++n )
				::lcl_DelSelBox( rTbl.GetTabLines()[ n ], rParam, nDistStt, sal_True );
		else
			for( sal_uInt16 n = 0; n < rTbl.GetTabLines().Count(); ++n )
				::lcl_InsSelBox( rTbl.GetTabLines()[ n ], rParam, nDistStt, sal_True );
	}

	// loeschen der gesamten Tabelle verhindern
	if( rParam.bBigger && rParam.aBoxes.Count() ==
		rTbl.GetTabSortBoxes().Count() )
		return 0;

	_FndBox* pFndBox = new _FndBox( 0, 0 );
	if( rParam.bBigger )
		pFndBox->SetTableLines( rParam.aBoxes, rTbl );
	else
	{
		_FndPara aPara( rParam.aBoxes, pFndBox );
		rTbl.GetTabLines().ForEach( &_FndLineCopyCol, &aPara );
		ASSERT( pFndBox->GetLines().Count(), "Wo sind die Boxen" );
		pFndBox->SetTableLines( rTbl );

		if( ppUndo )
			rTmpLst.Insert( &rTbl.GetTabSortBoxes(), 0, rTbl.GetTabSortBoxes().Count() );
	}

	//Lines fuer das Layout-Update herausuchen.
	pFndBox->DelFrms( rTbl );

	// TL_CHART2: this function gest called from SetColWidth exclusively,
	// thus it is currently speculated that nothing needs to be done here.
	// Note: that SetColWidth is currently not completely understood though :-(

	return pFndBox;
}

sal_Bool SwTable::SetColWidth( SwTableBox& rAktBox, sal_uInt16 eType,
						SwTwips nAbsDiff, SwTwips nRelDiff, SwUndo** ppUndo )
{
	SetHTMLTableLayout( 0 ); 	// MIB 9.7.97: HTML-Layout loeschen

	const SwFmtFrmSize& rSz = GetFrmFmt()->GetFrmSize();
	const SvxLRSpaceItem& rLR = GetFrmFmt()->GetLRSpace();

	_FndBox* pFndBox = 0;					// fuers Einfuegen/Loeschen
	SwTableSortBoxes aTmpLst( 0, 5 );		// fuers Undo
	sal_Bool bBigger,
		bRet = sal_False,
		bLeft = nsTblChgWidthHeightType::WH_COL_LEFT == ( eType & 0xff ) ||
				nsTblChgWidthHeightType::WH_CELL_LEFT == ( eType & 0xff ),
		bInsDel = 0 != (eType & nsTblChgWidthHeightType::WH_FLAG_INSDEL );
	sal_uInt16 n;
	sal_uLong nBoxIdx = rAktBox.GetSttIdx();

	// bestimme die akt. Kante der Box
	// wird nur fuer die Breitenmanipulation benoetigt!
	const SwTwips nDist = ::lcl_GetDistance( &rAktBox, bLeft );
    SwTwips nDistStt = 0;
	CR_SetBoxWidth aParam( eType, nRelDiff, nDist, rSz.GetWidth(),
							bLeft ? nDist : rSz.GetWidth() - nDist,
							(SwTableNode*)rAktBox.GetSttNd()->FindTableNode() );
	bBigger = aParam.bBigger;

	FN_lcl_SetBoxWidth fnSelBox, fnOtherBox;
	if( bInsDel )
	{
		if( bBigger )
		{
			fnSelBox = lcl_DelSelBox;
			fnOtherBox = lcl_DelOtherBox;
			aParam.nBoxWidth = (sal_uInt16)rAktBox.GetFrmFmt()->GetFrmSize().GetWidth();
			if( bLeft )
				nDistStt = rSz.GetWidth();
		}
		else
		{
			fnSelBox = lcl_InsSelBox;
			fnOtherBox = lcl_InsOtherBox;
		}
	}
	else
	{
		fnSelBox = lcl_SetSelBoxWidth;
		fnOtherBox = lcl_SetOtherBoxWidth;
	}


	switch( eType & 0xff )
	{
	case nsTblChgWidthHeightType::WH_COL_RIGHT:
	case nsTblChgWidthHeightType::WH_COL_LEFT:
		if( TBLVAR_CHGABS == eTblChgMode )
		{
			if( bInsDel )
				bBigger = !bBigger;

			// erstmal testen, ob ueberhaupt Platz ist
			sal_Bool bChgLRSpace = sal_True;
			if( bBigger )
			{
                if( GetFrmFmt()->getIDocumentSettingAccess()->get(IDocumentSettingAccess::BROWSE_MODE) &&
					!rSz.GetWidthPercent() )
				{
					bRet = rSz.GetWidth() < USHRT_MAX - nRelDiff;
					bChgLRSpace = bLeft ? rLR.GetLeft() >= nAbsDiff
										: rLR.GetRight() >= nAbsDiff;
				}
				else
					bRet = bLeft ? rLR.GetLeft() >= nAbsDiff
								 : rLR.GetRight() >= nAbsDiff;

				if( !bRet && bInsDel &&
					// auf der anderen Seite Platz?
					( bLeft ? rLR.GetRight() >= nAbsDiff
							: rLR.GetLeft() >= nAbsDiff ))
				{
					bRet = sal_True; bLeft = !bLeft;
				}

				if( !bRet )
				{
					// dann sich selbst rekursiv aufrufen; nur mit
					// einem anderen Mode -> proprotional
					TblChgMode eOld = eTblChgMode;
					eTblChgMode = TBLFIX_CHGPROP;

					bRet = SetColWidth( rAktBox, eType, nAbsDiff, nRelDiff,
										ppUndo );
					eTblChgMode = eOld;
					return bRet;
				}
			}
			else
			{
				bRet = sal_True;
				for( n = 0; n < aLines.Count(); ++n )
				{
					aParam.LoopClear();
					if( !(*fnSelBox)( aLines[ n ], aParam, nDistStt, sal_True ))
					{
						bRet = sal_False;
						break;
					}
				}
			}

			if( bRet )
			{
				if( bInsDel )
				{
					pFndBox = ::lcl_SaveInsDelData( aParam, ppUndo,
													aTmpLst, nDistStt );
					if( aParam.bBigger && aParam.aBoxes.Count() ==
									aSortCntBoxes.Count() )
					{
						// dies gesamte Tabelle soll geloescht werden!!
						GetFrmFmt()->GetDoc()->DeleteRowCol( aParam.aBoxes );
						return sal_False;
					}

					if( ppUndo )
						*ppUndo = aParam.CreateUndo(
										aParam.bBigger ? UNDO_COL_DELETE
													   : UNDO_TABLE_INSCOL );
				}
				else if( ppUndo )
					*ppUndo = new SwUndoAttrTbl( *aParam.pTblNd, sal_True );

				long nFrmWidth = LONG_MAX;
				LockModify();
				SwFmtFrmSize aSz( rSz );
				SvxLRSpaceItem aLR( rLR );
				if( bBigger )
				{
					// falls die Tabelle keinen Platz zum Wachsen hat, dann
					// muessen wir welchen schaffen!
					if( aSz.GetWidth() + nRelDiff > USHRT_MAX )
					{
						// dann mal herunterbrechen auf USHRT_MAX / 2
						CR_SetBoxWidth aTmpPara( 0, aSz.GetWidth() / 2,
										0, aSz.GetWidth(), aSz.GetWidth(), aParam.pTblNd );
						for( sal_uInt16 nLn = 0; nLn < aLines.Count(); ++nLn )
							::lcl_AjustLines( aLines[ nLn ], aTmpPara );
						aSz.SetWidth( aSz.GetWidth() / 2 );
						aParam.nDiff = nRelDiff /= 2;
						aParam.nSide /= 2;
						aParam.nMaxSize /= 2;
					}

					if( bLeft )
						aLR.SetLeft( sal_uInt16( aLR.GetLeft() - nAbsDiff ) );
					else
						aLR.SetRight( sal_uInt16( aLR.GetRight() - nAbsDiff ) );
				}
				else if( bLeft )
					aLR.SetLeft( sal_uInt16( aLR.GetLeft() + nAbsDiff ) );
				else
					aLR.SetRight( sal_uInt16( aLR.GetRight() + nAbsDiff ) );

				if( bChgLRSpace )
                    GetFrmFmt()->SetFmtAttr( aLR );
				const SwFmtHoriOrient& rHOri = GetFrmFmt()->GetHoriOrient();
                if( text::HoriOrientation::FULL == rHOri.GetHoriOrient() ||
                    (text::HoriOrientation::LEFT == rHOri.GetHoriOrient() && aLR.GetLeft()) ||
                    (text::HoriOrientation::RIGHT == rHOri.GetHoriOrient() && aLR.GetRight()))
				{
					SwFmtHoriOrient aHOri( rHOri );
                    aHOri.SetHoriOrient( text::HoriOrientation::NONE );
                    GetFrmFmt()->SetFmtAttr( aHOri );

					// sollte die Tabelle noch auf relativen Werten
					// (USHRT_MAX) stehen dann muss es jetzt auf absolute
					// umgerechnet werden. Bug 61494
                    if( GetFrmFmt()->getIDocumentSettingAccess()->get(IDocumentSettingAccess::BROWSE_MODE) &&
                        !rSz.GetWidthPercent() )
					{
	                    SwTabFrm* pTabFrm = SwIterator<SwTabFrm,SwFmt>::FirstElement( *GetFrmFmt() );
						if( pTabFrm &&
							pTabFrm->Prt().Width() != rSz.GetWidth() )
						{
							nFrmWidth = pTabFrm->Prt().Width();
							if( bBigger )
								nFrmWidth += nAbsDiff;
							else
								nFrmWidth -= nAbsDiff;
						}
					}
				}

				if( bBigger )
					aSz.SetWidth( aSz.GetWidth() + nRelDiff );
				else
					aSz.SetWidth( aSz.GetWidth() - nRelDiff );

				if( rSz.GetWidthPercent() )
					aSz.SetWidthPercent( static_cast<sal_uInt8>(( aSz.GetWidth() * 100 ) /
						( aSz.GetWidth() + aLR.GetRight() + aLR.GetLeft())));

                GetFrmFmt()->SetFmtAttr( aSz );
				aParam.nTblWidth = sal_uInt16( aSz.GetWidth() );

				UnlockModify();

				for( n = aLines.Count(); n; )
				{
					--n;
					aParam.LoopClear();
					(*fnSelBox)( aLines[ n ], aParam, nDistStt, sal_False );
				}

				// sollte die Tabelle noch auf relativen Werten
				// (USHRT_MAX) stehen dann muss es jetzt auf absolute
				// umgerechnet werden. Bug 61494
				if( LONG_MAX != nFrmWidth )
				{
					SwFmtFrmSize aAbsSz( aSz );
                    aAbsSz.SetWidth( nFrmWidth );
                    GetFrmFmt()->SetFmtAttr( aAbsSz );
				}
			}
		}
		else if( bInsDel ||
				( bLeft ? nDist : Abs( rSz.GetWidth() - nDist ) > COLFUZZY ) )
		{
			bRet = sal_True;
			if( bLeft && TBLFIX_CHGABS == eTblChgMode && !bInsDel )
				aParam.bBigger = !bBigger;

			// erstmal testen, ob ueberhaupt Platz ist
			if( bInsDel )
			{
				if( aParam.bBigger )
				{
					for( n = 0; n < aLines.Count(); ++n )
					{
						aParam.LoopClear();
						if( !(*fnSelBox)( aLines[ n ], aParam, nDistStt, sal_True ))
						{
							bRet = sal_False;
							break;
						}
					}
				}
				else
				{
					if( 0 != ( bRet = bLeft ? nDist != 0
											: ( rSz.GetWidth() - nDist ) > COLFUZZY ) )
					{
						for( n = 0; n < aLines.Count(); ++n )
						{
							aParam.LoopClear();
							if( !(*fnOtherBox)( aLines[ n ], aParam, 0, sal_True ))
							{
								bRet = sal_False;
								break;
							}
						}
						if( bRet && !aParam.bAnyBoxFnd )
							bRet = sal_False;
					}

					if( !bRet && rAktBox.GetFrmFmt()->GetFrmSize().GetWidth()
						- nRelDiff > COLFUZZY +
							( 567 / 2 /* min. 0,5 cm Platz lassen*/) )
					{
						// dann den Platz von der akt. Zelle nehmen
						aParam.bSplittBox = sal_True;
						// aber das muss auch mal getestet werden!
						bRet = sal_True;

						for( n = 0; n < aLines.Count(); ++n )
						{
							aParam.LoopClear();
						}
					}
				}
			}
			else if( aParam.bBigger )
			{
				for( n = 0; n < aLines.Count(); ++n )
				{
					aParam.LoopClear();
					if( !(*fnOtherBox)( aLines[ n ], aParam, 0, sal_True ))
					{
				for( n = 0; n < aLines.Count(); ++n )
				{
					aParam.LoopClear();
				}
			}

			// wenn ja, dann setzen
			if( bRet )
			{
				CR_SetBoxWidth aParam1( aParam );
				if( bInsDel )
				{
					aParam1.bBigger = !aParam.bBigger;
					pFndBox = ::lcl_SaveInsDelData( aParam, ppUndo,
													aTmpLst, nDistStt );
					for( n = aLines.Count(); n; )
					{
						--n;
						aParam.LoopClear();
						aParam1.LoopClear();
						(*fnSelBox)( aLines[ n ], aParam, nDistStt, sal_False );
						(*fnOtherBox)( aLines[ n ], aParam1, nDistStt, sal_False );
					}
				}
				else
					for( n = aLines.Count(); n; )
					{
						--n;
						aParam.LoopClear();
						aParam1.LoopClear();
						(*fnOtherBox)( aLines[ n ], aParam1, nDistStt, sal_False );
						(*fnSelBox)( aLines[ n ], aParam, nDistStt, sal_False );
					}
			}
		}
		break;

	case nsTblChgWidthHeightType::WH_CELL_RIGHT:
	case nsTblChgWidthHeightType::WH_CELL_LEFT:
		if( TBLVAR_CHGABS == eTblChgMode )
		{
			// dann sich selbst rekursiv aufrufen; nur mit
			// einem anderen Mode -> Nachbarn
			TblChgMode eOld = eTblChgMode;
			eTblChgMode = TBLFIX_CHGABS;

			bRet = SetColWidth( rAktBox, eType, nAbsDiff, nRelDiff,
								ppUndo );
			eTblChgMode = eOld;
			return bRet;
		}
		else if( bInsDel || ( bLeft ? nDist
									: (rSz.GetWidth() - nDist) > COLFUZZY ))
		{
			if( bLeft && TBLFIX_CHGABS == eTblChgMode && !bInsDel )
				aParam.bBigger = !bBigger;

			// erstmal testen, ob ueberhaupt Platz ist
			SwTableBox* pBox = &rAktBox;
			SwTableLine* pLine = rAktBox.GetUpper();
			while( pLine->GetUpper() )
			{
				sal_uInt16 nPos = pLine->GetTabBoxes().C40_GETPOS( SwTableBox, pBox );
				if( bLeft ? nPos : nPos + 1 != pLine->GetTabBoxes().Count() )
					break;

				pBox = pLine->GetUpper();
				pLine = pBox->GetUpper();
			}

			if( pLine->GetUpper() )
			{
				// dann muss die Distanz wieder korriegiert werden!
				aParam.nSide -= ::lcl_GetDistance( pLine->GetUpper(), sal_True );

				if( bLeft )
					aParam.nMaxSize = aParam.nSide;
				else
					aParam.nMaxSize = pLine->GetUpper()->GetFrmFmt()->
									GetFrmSize().GetWidth() - aParam.nSide;
			}

			// erstmal testen, ob ueberhaupt Platz ist
			if( bInsDel )
			{
				if( 0 != ( bRet = bLeft ? nDist != 0
								: ( rSz.GetWidth() - nDist ) > COLFUZZY ) &&
					!aParam.bBigger )
				{
                    bRet = (*fnOtherBox)( pLine, aParam, 0, sal_True );
					if( bRet && !aParam.bAnyBoxFnd )
						bRet = sal_False;
				}

				if( !bRet && !aParam.bBigger && rAktBox.GetFrmFmt()->
					GetFrmSize().GetWidth() - nRelDiff > COLFUZZY +
						( 567 / 2 /* min. 0,5 cm Platz lassen*/) )
				{
					// dann den Platz von der akt. Zelle nehmen
					aParam.bSplittBox = sal_True;
					bRet = sal_True;
				}
			}
			else
			{
				FN_lcl_SetBoxWidth fnTmp = aParam.bBigger ? fnOtherBox : fnSelBox;
				bRet = (*fnTmp)( pLine, aParam, nDistStt, sal_True );
			}

		}
		break;

	}

	if( pFndBox )
	{
		// dann raeume die Struktur aller Lines auf
		GCLines();

		//Layout updaten
		if( !bBigger || pFndBox->AreLinesToRestore( *this ) )
			pFndBox->MakeFrms( *this );

		// TL_CHART2: it is currently unclear if sth has to be done here.
		// The function name hints that nothing needs to be done, on the other
		// hand there is a case where sth gets deleted.  :-(

		delete pFndBox;

		if( ppUndo && *ppUndo )
		{
			aParam.pUndo->SetColWidthParam( nBoxIdx, static_cast<sal_uInt16>(eTblChgMode), eType,
											nAbsDiff, nRelDiff );
			if( !aParam.bBigger )
				aParam.pUndo->SaveNewBoxes( *aParam.pTblNd, aTmpLst );
		}
	}

	if( bRet )
	{
		CHECKBOXWIDTH
        CHECKTABLELAYOUT
	}

	return bRet;
}
/* */


void SetLineHeight( SwTableLine& rLine, SwTwips nOldHeight, SwTwips nNewHeight,
					sal_Bool bMinSize )
{
	SwLayoutFrm* pLineFrm = GetRowFrm( rLine );
	ASSERT( pLineFrm, "wo ist der Frm von der SwTableLine?" );

	SwFrmFmt* pFmt = rLine.ClaimFrmFmt();

	SwTwips nMyNewH, nMyOldH = pLineFrm->Frm().Height();
	if( !nOldHeight )						// die BaseLine und absolut
		nMyNewH = nMyOldH + nNewHeight;
	else
	{
		// moeglichst genau rechnen
		Fraction aTmp( nMyOldH );
		aTmp *= Fraction( nNewHeight, nOldHeight );
		aTmp += Fraction( 1, 2 );		// ggfs. aufrunden
		nMyNewH = aTmp;
	}

	SwFrmSize eSize = ATT_MIN_SIZE;
	if( !bMinSize &&
		( nMyOldH - nMyNewH ) > ( CalcRowRstHeight( pLineFrm ) + ROWFUZZY ))
		eSize = ATT_FIX_SIZE;

    pFmt->SetFmtAttr( SwFmtFrmSize( eSize, 0, nMyNewH ) );

	// erst alle inneren anpassen
	SwTableBoxes& rBoxes = rLine.GetTabBoxes();
	for( sal_uInt16 n = 0; n < rBoxes.Count(); ++n )
	{
		SwTableBox& rBox = *rBoxes[ n ];
		for( sal_uInt16 i = 0; i < rBox.GetTabLines().Count(); ++i )
			SetLineHeight( *rBox.GetTabLines()[ i ], nMyOldH, nMyNewH, bMinSize );
	}
}



sal_Bool lcl_InsDelSelLine( SwTableLine* pLine, CR_SetLineHeight& rParam,
							SwTwips nDist, sal_Bool bCheck )
{
	sal_Bool bRet = sal_True;
	if( !bCheck )
	{
		SwTableBoxes& rBoxes = pLine->GetTabBoxes();
		SwDoc* pDoc = pLine->GetFrmFmt()->GetDoc();
		if( !rParam.bBigger )
		{
			sal_uInt16 n;

			for( n = rBoxes.Count(); n; )
				::lcl_SaveUpperLowerBorder( rParam.pTblNd->GetTable(),
													*rBoxes[ --n ],
													rParam.aShareFmts );
			for( n = rBoxes.Count(); n; )
				::_DeleteBox( rParam.pTblNd->GetTable(),
									rBoxes[ --n ], rParam.pUndo, sal_False,
									sal_False, &rParam.aShareFmts );
		}
		else
		{
			// Zeile einfuegen
			SwTableLine* pNewLine = new SwTableLine( (SwTableLineFmt*)pLine->GetFrmFmt(),
										rBoxes.Count(), pLine->GetUpper() );
			SwTableLines* pLines;
			if( pLine->GetUpper() )
				pLines = &pLine->GetUpper()->GetTabLines();
			else
				pLines = &rParam.pTblNd->GetTable().GetTabLines();
			sal_uInt16 nPos = pLines->C40_GETPOS( SwTableLine, pLine );
			if( !rParam.bTop )
				++nPos;
			pLines->C40_INSERT( SwTableLine, pNewLine, nPos );

			SwFrmFmt* pNewFmt = pNewLine->ClaimFrmFmt();
            pNewFmt->SetFmtAttr( SwFmtFrmSize( ATT_MIN_SIZE, 0, nDist ) );

			// und noch mal die Anzahl Boxen erzeugen
			SwTableBoxes& rNewBoxes = pNewLine->GetTabBoxes();
			for( sal_uInt16 n = 0; n < rBoxes.Count(); ++n )
			{
				SwTwips nWidth = 0;
				SwTableBox* pOld = rBoxes[ n ];
				if( !pOld->GetSttNd() )
				{
					// keine normale "Content"-Box also auf die 1. naechste
					// Box zurueckfallen
					nWidth = pOld->GetFrmFmt()->GetFrmSize().GetWidth();
					while( !pOld->GetSttNd() )
						pOld = pOld->GetTabLines()[ 0 ]->GetTabBoxes()[ 0 ];
				}
				::_InsTblBox( pDoc, rParam.pTblNd, pNewLine,
									(SwTableBoxFmt*)pOld->GetFrmFmt(), pOld, n );

				// Sonderbehandlung fuer Umrandung die Obere muss
				// entfernt werden
				const SvxBoxItem& rBoxItem = pOld->GetFrmFmt()->GetBox();
				if( rBoxItem.GetTop() )
				{
					SvxBoxItem aTmp( rBoxItem );
					aTmp.SetLine( 0, BOX_LINE_TOP );
                    rParam.aShareFmts.SetAttr( rParam.bTop
												? *pOld
												: *rNewBoxes[ n ], aTmp );
				}

				if( nWidth )
                    rParam.aShareFmts.SetAttr( *rNewBoxes[ n ],
								SwFmtFrmSize( ATT_FIX_SIZE, nWidth, 0 ) );
			}
		}
	}
	else
	{
		// Boxen einsammeln!
		SwTableBoxes& rBoxes = pLine->GetTabBoxes();
		for( sal_uInt16 n = rBoxes.Count(); n; )
		{
			SwTableBox* pBox = rBoxes[ --n ];
			if( pBox->GetFrmFmt()->GetProtect().IsCntntProtected() )
				return sal_False;

			if( pBox->GetSttNd() )
				rParam.aBoxes.Insert( pBox );
			else
			{
				for( sal_uInt16 i = pBox->GetTabLines().Count(); i; )
					lcl_InsDelSelLine( pBox->GetTabLines()[ --i ],
										rParam, 0, sal_True );
			}
		}
	}
	return bRet;
}

sal_Bool SwTable::SetRowHeight( SwTableBox& rAktBox, sal_uInt16 eType,
						SwTwips nAbsDiff, SwTwips nRelDiff,SwUndo** ppUndo )
{
	SwTableLine* pLine = rAktBox.GetUpper();

	SwTableLine* pBaseLine = pLine;
	while( pBaseLine->GetUpper() )
		pBaseLine = pBaseLine->GetUpper()->GetUpper();

	_FndBox* pFndBox = 0;					// fuers Einfuegen/Loeschen
	SwTableSortBoxes aTmpLst( 0, 5 );		// fuers Undo
	sal_Bool bBigger,
		bRet = sal_False,
		bTop = nsTblChgWidthHeightType::WH_ROW_TOP == ( eType & 0xff ) ||
				nsTblChgWidthHeightType::WH_CELL_TOP == ( eType & 0xff ),
		bInsDel = 0 != (eType & nsTblChgWidthHeightType::WH_FLAG_INSDEL );
	sal_uInt16 n, nBaseLinePos = GetTabLines().C40_GETPOS( SwTableLine, pBaseLine );
	sal_uLong nBoxIdx = rAktBox.GetSttIdx();

	CR_SetLineHeight aParam( eType,
						(SwTableNode*)rAktBox.GetSttNd()->FindTableNode() );
	bBigger = aParam.bBigger;

	FN_lcl_SetLineHeight fnSelLine, fnOtherLine = lcl_SetOtherLineHeight;
	if( bInsDel )
		fnSelLine = lcl_InsDelSelLine;
	else
		fnSelLine = lcl_SetSelLineHeight;

	SwTableLines* pLines = &aLines;

	// wie kommt man an die Hoehen heran?
	switch( eType & 0xff )
	{
	case nsTblChgWidthHeightType::WH_CELL_TOP:
	case nsTblChgWidthHeightType::WH_CELL_BOTTOM:
		if( pLine == pBaseLine )
			break;	// dann geht es nicht!

		// ist eine verschachtelte Line (Box!)
		pLines = &pLine->GetUpper()->GetTabLines();
		nBaseLinePos = pLines->C40_GETPOS( SwTableLine, pLine );
		pBaseLine = pLine;
		// kein break!

	case nsTblChgWidthHeightType::WH_ROW_TOP:
	case nsTblChgWidthHeightType::WH_ROW_BOTTOM:
		{
			if( bInsDel && !bBigger )		// um wieviel wird es Hoeher?
			{
				nAbsDiff = GetRowFrm( *pBaseLine )->Frm().Height();
			}

			if( TBLVAR_CHGABS == eTblChgMode )
			{
				// erstmal testen, ob ueberhaupt Platz ist
				if( bBigger )
				{
					bRet = sal_True;
// was ist mit Top, was ist mit Tabelle im Rahmen oder in Kopf-/Fusszeile
// mit fester Hoehe ??
					if( !bRet )
					{
						// dann sich selbst rekursiv aufrufen; nur mit
						// einem anderen Mode -> proprotional
						TblChgMode eOld = eTblChgMode;
						eTblChgMode = TBLFIX_CHGPROP;

						bRet = SetRowHeight( rAktBox, eType, nAbsDiff,
											nRelDiff, ppUndo );

						eTblChgMode = eOld;
						return bRet;
					}
				}
				else
					bRet = (*fnSelLine)( (*pLines)[ nBaseLinePos ], aParam,
										nAbsDiff, sal_True );

				if( bRet )
				{
					if( bInsDel )
					{
						if( !aParam.aBoxes.Count() )
							::lcl_InsDelSelLine( (*pLines)[ nBaseLinePos ],
													aParam, 0, sal_True );

						pFndBox = ::lcl_SaveInsDelData( aParam, ppUndo, aTmpLst );

                        // #110525# delete complete table when last row is
                        // deleted
                        if( !bBigger &&
                            aParam.aBoxes.Count() == aSortCntBoxes.Count() )
                        {
                            GetFrmFmt()->GetDoc()->DeleteRowCol( aParam.aBoxes );
                            return sal_False;
                        }


						if( ppUndo )
                            *ppUndo = aParam.CreateUndo(
										bBigger ? UNDO_TABLE_INSROW
                                                : UNDO_ROW_DELETE );
					}
					else if( ppUndo )
						*ppUndo = new SwUndoAttrTbl( *aParam.pTblNd, sal_True );

					(*fnSelLine)( (*pLines)[ nBaseLinePos ], aParam,
									nAbsDiff, sal_False );
				}
			}
			else
			{
				bRet = sal_True;
				sal_uInt16 nStt, nEnd;
				if( bTop )
					nStt = 0, nEnd = nBaseLinePos;
				else
					nStt = nBaseLinePos + 1, nEnd = pLines->Count();

				// die akt. Hoehe der Lines besorgen
				if( TBLFIX_CHGPROP == eTblChgMode )
				{
					for( n = nStt; n < nEnd; ++n )
					{
						SwLayoutFrm* pLineFrm = GetRowFrm( *(*pLines)[ n ] );
						ASSERT( pLineFrm, "wo ist der Frm von der SwTableLine?" );
						aParam.nMaxSpace += CalcRowRstHeight( pLineFrm );
						aParam.nMaxHeight += pLineFrm->Frm().Height();
					}
					if( bBigger && aParam.nMaxSpace < nAbsDiff )
						bRet = sal_False;
				}
				else
				{
					if( bTop ? nEnd : nStt < nEnd  )
					{
						if( bTop )
							nStt = nEnd - 1;
						else
							nEnd = nStt + 1;
					}
					else
						bRet = sal_False;
				}

				if( bRet )
				{
					if( bBigger )
					{
						for( n = nStt; n < nEnd; ++n )
						{
							if( !(*fnOtherLine)( (*pLines)[ n ], aParam,
													nAbsDiff, sal_True ))
							{
								bRet = sal_False;
								break;
							}
						}
					}
					// dann mal anpassen
					if( bInsDel )
					{
						// dann muss der gesamte Platz auf alle Lines
						// gleichmaessig verteilt werden. Dafuer wird die
						// Anzahl benoetigt
						aParam1.nLines = nEnd - nStt;
						(*fnSelLine)( (*pLines)[ nBaseLinePos ], aParam,
										nAbsDiff, sal_False );
						for( n = nStt; n < nEnd; ++n )
							(*fnOtherLine)( (*pLines)[ n ], aParam1,
											nAbsDiff, sal_False );
					}
					else
					{
						for( n = nStt; n < nEnd; ++n )
							(*fnOtherLine)( (*pLines)[ n ], aParam1,
											nAbsDiff, sal_False );
					// dann sich selbst rekursiv aufrufen; nur mit
					// einem anderen Mode -> proprotional
					TblChgMode eOld = eTblChgMode;
					eTblChgMode = TBLVAR_CHGABS;

					bRet = SetRowHeight( rAktBox, eType, nAbsDiff,
										nRelDiff, ppUndo );

					eTblChgMode = eOld;
					pFndBox = 0;
				}
			}
		}
		break;
	}

	if( pFndBox )
	{
		// dann raeume die Struktur aller Lines auf
		GCLines();

		//Layout updaten
		if( bBigger || pFndBox->AreLinesToRestore( *this ) )
			pFndBox->MakeFrms( *this );

		// TL_CHART2: it is currently unclear if sth has to be done here.

		delete pFndBox;

	}

    CHECKTABLELAYOUT

	return bRet;
}

/* */

SwFrmFmt* SwShareBoxFmt::GetFormat( long nWidth ) const
{
	SwFrmFmt *pRet = 0, *pTmp;
	for( sal_uInt16 n = aNewFmts.Count(); n; )
		if( ( pTmp = (SwFrmFmt*)aNewFmts[ --n ])->GetFrmSize().GetWidth()
				== nWidth )
		{
			pRet = pTmp;
			break;
		}
	return pRet;
}

SwFrmFmt* SwShareBoxFmt::GetFormat( const SfxPoolItem& rItem ) const
{
	const SfxPoolItem* pItem;
	sal_uInt16 nWhich = rItem.Which();
	SwFrmFmt *pRet = 0, *pTmp;
    const SfxPoolItem& rFrmSz = pOldFmt->GetFmtAttr( RES_FRM_SIZE, sal_False );
	return pRet;
}

void SwShareBoxFmt::AddFormat( const SwFrmFmt& rNew )
{
	void* pFmt = (void*)&rNew;
	aNewFmts.Insert( pFmt, aNewFmts.Count() );
}

sal_Bool SwShareBoxFmt::RemoveFormat( const SwFrmFmt& rFmt )
{
	// returnt sal_True, wenn geloescht werden kann
	if( pOldFmt == &rFmt )
		return sal_True;

	void* p = (void*)&rFmt;
	sal_uInt16 nFnd = aNewFmts.GetPos( p );
	if( USHRT_MAX != nFnd )
		aNewFmts.Remove( nFnd );
	return 0 == aNewFmts.Count();
}

SwShareBoxFmts::~SwShareBoxFmts()
{
}

SwFrmFmt* SwShareBoxFmts::GetFormat( const SwFrmFmt& rFmt, long nWidth ) const
{
	sal_uInt16 nPos;
	return Seek_Entry( rFmt, &nPos )
					? aShareArr[ nPos ]->GetFormat( nWidth )
					: 0;
}

void SwShareBoxFmts::AddFormat( const SwFrmFmt& rOld, const SwFrmFmt& rNew )
{
	// wenn das Format nicht geshared ist, braucht es auch nicht in die
	// Liste aufgenommen werden. Denn es gibt keinen 2. der es sucht.
//leider werden auch die CellFrms gefunden
//	if( !rOld.IsLastDepend() )
	{
		sal_uInt16 nPos;
		SwShareBoxFmt* pEntry;
		if( !Seek_Entry( rOld, &nPos ))
		{
			pEntry = new SwShareBoxFmt( rOld );
			aShareArr.C40_INSERT( SwShareBoxFmt, pEntry, nPos );
		}
		else
			pEntry = aShareArr[ nPos ];

		pEntry->AddFormat( rNew );
	}
	SwClient aCl;
	SwFrmFmt* pOld = 0;
	if( pBox )
	{
		pOld = pBox->GetFrmFmt();
		pOld->Add( &aCl );
		pBox->ChgFrmFmt( (SwTableBoxFmt*)&rFmt );
	}
	else if( pLn )
	{
		pOld = pLn->GetFrmFmt();
		pOld->Add( &aCl );
		pLn->ChgFrmFmt( (SwTableLineFmt*)&rFmt );
	}
	if( pOld && pOld->IsLastDepend() )
	{
		RemoveFormat( *pOld );
		delete pOld;
	}
}

void SwShareBoxFmts::SetSize( SwTableBox& rBox, const SwFmtFrmSize& rSz )
{
	SwFrmFmt *pBoxFmt = rBox.GetFrmFmt(),
			 *pRet = GetFormat( *pBoxFmt, rSz.GetWidth() );
	if( pRet )
		ChangeFrmFmt( &rBox, 0, *pRet );
	else
	{
		pRet = rBox.ClaimFrmFmt();
        pRet->SetFmtAttr( rSz );
		AddFormat( *pBoxFmt, *pRet );
	}
	SwFrmFmt *pBoxFmt = rBox.GetFrmFmt(),
			 *pRet = GetFormat( *pBoxFmt, rItem );
	if( pRet )
		ChangeFrmFmt( &rBox, 0, *pRet );
	else
	{
		pRet = rBox.ClaimFrmFmt();
        pRet->SetFmtAttr( rItem );
		AddFormat( *pBoxFmt, *pRet );
	}
}

void SwShareBoxFmts::SetAttr( SwTableLine& rLine, const SfxPoolItem& rItem )
{
	SwFrmFmt *pLineFmt = rLine.GetFrmFmt(),
			 *pRet = GetFormat( *pLineFmt, rItem );
	if( pRet )
		ChangeFrmFmt( 0, &rLine, *pRet );
	else
	{
		pRet = rLine.ClaimFrmFmt();
        pRet->SetFmtAttr( rItem );
		AddFormat( *pLineFmt, *pRet );
	}
}

void SwShareBoxFmts::RemoveFormat( const SwFrmFmt& rFmt )
{
	for( sal_uInt16 i = aShareArr.Count(); i; )
		if( aShareArr[ --i ]->RemoveFormat( rFmt ))
			aShareArr.DeleteAndDestroy( i );
}

sal_Bool SwShareBoxFmts::Seek_Entry( const SwFrmFmt& rFmt, sal_uInt16* pPos ) const
{
	sal_uLong nIdx = (sal_uLong)&rFmt;
	sal_uInt16 nO = aShareArr.Count(), nM, nU = 0;
	if( nO > 0 )
	{
		nO--;
		while( nU <= nO )
		{
			nM = nU + ( nO - nU ) / 2;
			sal_uLong nFmt = (sal_uLong)&aShareArr[ nM ]->GetOldFormat();
			if( nFmt == nIdx )
			{
				if( pPos )
					*pPos = nM;
				return sal_True;
			}
			else if( nFmt < nIdx )
				nU = nM + 1;
			else if( nM == 0 )
			{
				if( pPos )
					*pPos = nU;
				return sal_False;
			}
			else
				nO = nM - 1;
		}
	}
	if( pPos )
		*pPos = nU;
	return sal_False;
}
