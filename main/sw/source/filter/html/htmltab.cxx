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
//#define TEST_RESIZE


#include "hintids.hxx"
#include <vcl/svapp.hxx>
#ifndef _WRKWIN_HXX //autogen
#include <vcl/wrkwin.hxx>
#endif
#include <editeng/boxitem.hxx>
#include <editeng/brshitem.hxx>
#include <editeng/adjitem.hxx>
#include <editeng/fhgtitem.hxx>
#include <editeng/ulspitem.hxx>
#include <editeng/lrspitem.hxx>
#include <editeng/brkitem.hxx>
#include <editeng/spltitem.hxx>
#include <svtools/htmltokn.h>
#include <svtools/htmlkywd.hxx>
#include <svl/urihelper.hxx>


#include <fmtornt.hxx>
#include <frmfmt.hxx>
#include <fmtfsize.hxx>
#include <fmtsrnd.hxx>
#include <fmtpdsc.hxx>
#include <fmtcntnt.hxx>
#include <fmtanchr.hxx>
#include <fmtlsplt.hxx>
#include "frmatr.hxx"
#include "pam.hxx"
#include "doc.hxx"
#include "ndtxt.hxx"
#include "shellio.hxx"
#include "poolfmt.hxx"
#include "swtable.hxx"
#include "cellatr.hxx"
#ifdef TEST_RESIZE
#include "viewsh.hxx"
#endif
#include "htmltbl.hxx"
#include "swtblfmt.hxx"
#include "htmlnum.hxx"
#include "swhtml.hxx"
#include "swcss1.hxx"
#include <numrule.hxx>

#define NETSCAPE_DFLT_BORDER 1
#define NETSCAPE_DFLT_CELLPADDING 1
#define NETSCAPE_DFLT_CELLSPACING 2

//#define FIX56334

using namespace ::com::sun::star;


static HTMLOptionEnum __FAR_DATA aHTMLTblVAlignTable[] =
{
	{ OOO_STRING_SVTOOLS_HTML_VA_top,         text::VertOrientation::NONE       },
	{ OOO_STRING_SVTOOLS_HTML_VA_middle,      text::VertOrientation::CENTER     },
	{ OOO_STRING_SVTOOLS_HTML_VA_bottom,      text::VertOrientation::BOTTOM     },
	{ 0,					0				}
};



// Die Optionen eines Table-Tags





HTMLTableCell::~HTMLTableCell()
{
}



void HTMLTableRow::Shrink( sal_uInt16 nCells )
{
	ASSERT( nCells < pCells->Count(), "Anzahl Zellen falsch" );

#ifdef DBG_UTIL
	 sal_uInt16 nEnd = pCells->Count();
#endif
#ifdef DBG_UTIL
	for( i=nCells; i<nEnd; i++ )
	{
		HTMLTableCell *pCell = (*pCells)[i];
		ASSERT( pCell->GetRowSpan() == 1,
				"RowSpan von zu loesender Zelle ist falsch" );
	if( bRelWidth==bRelWdth )
	{
		if( nWdth > nWidth )
			nWidth = nWdth;
	}
	else
		nWidth = nWdth;
	bRelWidth = bRelWdth;
}







void HTMLTable::FixRowSpan( sal_uInt16 nRow, sal_uInt16 nCol,
							const HTMLTableCnts *pCnts )
{
	sal_uInt16 nRowSpan=1;
	HTMLTableCell *pCell;
	while( ( pCell=GetCell(nRow,nCol), pCell->GetContents()==pCnts ) )
	{
	ASSERT( pPrevCnts, "keine gefuellte Vorgaenger-Zelle gefunden" );
	if( !pPrevCnts )
	{
		pPrevCnts = GetCell(0,0)->GetContents();
		if( !pPrevCnts )
			return pPrevStNd;
	}

	while( pPrevCnts->Next() )
		pPrevCnts = pPrevCnts->Next();

	return ( pPrevCnts->GetStartNode() ? pPrevCnts->GetStartNode()
			   : pPrevCnts->GetTable()->GetPrevBoxStartNode( USHRT_MAX, USHRT_MAX ) );
}



sal_uInt16 HTMLTable::GetTopCellSpace( sal_uInt16 nRow, sal_uInt16 nRowSpan,
								   sal_Bool bSwBorders ) const
{
	sal_uInt16 nSpace = nCellPadding;

	if( nRow == 0 )
	{
		nSpace += nBorder + nCellSpacing;
		if( bSwBorders )
		{
		ASSERT( !nCellPadding, "GetTopCellSpace: CELLPADDING!=0" );
		// Wenn die Gegenueberliegende Seite umrandet ist muessen
		// wir zumindest den minimalen Abstand zum Inhalt
		// beruecksichtigen. (Koennte man zusaetzlich auch an
		// nCellPadding festmachen.)
		nSpace = MIN_BORDER_DIST;
	}

	return nSpace;
}

sal_uInt16 HTMLTable::GetBottomCellSpace( sal_uInt16 nRow, sal_uInt16 nRowSpan,
									  sal_Bool bSwBorders ) const
{
	sal_uInt16 nSpace = nCellSpacing + nCellPadding;

	if( nRow+nRowSpan == nRows )
	{
        nSpace = nSpace + nBorder;

		if( bSwBorders )
		{
		if( ((*pRows)[nRow+nRowSpan+1])->bBottomBorder )
		{
			ASSERT( GetBorderWidth( aTopBorderLine, sal_True ) > 0,
					"GetBottomCellSpace: |aTopLine| == 0" );
			ASSERT( !nCellPadding, "GetBottomCellSpace: CELLPADDING!=0" );
			// Wenn die Gegenueberliegende Seite umrandet ist muessen
			// wir zumindest den minimalen Abstand zum Inhalt
			// beruecksichtigen. (Koennte man zusaetzlich auch an
			// nCellPadding festmachen.)
			nSpace = MIN_BORDER_DIST;
		}
	}

	return nSpace;
}


void HTMLTable::FixFillerFrameFmt( SwTableBox *pBox, sal_Bool bRight ) const
{
	SwFrmFmt *pFrmFmt = pBox->ClaimFrmFmt();

	if( bFillerTopBorder || bFillerBottomBorder ||
		(!bRight && bInhLeftBorder) || (bRight && bInhRightBorder) )
	{
        SvxBoxItem aBoxItem( RES_BOX );
		if( bFillerTopBorder )
			aBoxItem.SetLine( &aTopBorderLine, BOX_LINE_TOP );
		if( bFillerBottomBorder )
			aBoxItem.SetLine( &aBottomBorderLine, BOX_LINE_BOTTOM );
		if( !bRight && bInhLeftBorder )
			aBoxItem.SetLine( &aInhLeftBorderLine, BOX_LINE_LEFT );
		if( bRight && bInhRightBorder )
			aBoxItem.SetLine( &aInhRightBorderLine, BOX_LINE_RIGHT );
		aBoxItem.SetDistance( MIN_BORDER_DIST );
        pFrmFmt->SetFmtAttr( aBoxItem );
	}
	else
	{
        pFrmFmt->ResetFmtAttr( RES_BOX );
	}

	if( GetInhBGBrush() )
        pFrmFmt->SetFmtAttr( *GetInhBGBrush() );
	else
        pFrmFmt->ResetFmtAttr( RES_BACKGROUND );

    pFrmFmt->ResetFmtAttr( RES_VERT_ORIENT );
    pFrmFmt->ResetFmtAttr( RES_BOXATR_FORMAT );
}

SwTableBox *HTMLTable::NewTableBox( const SwStartNode *pStNd,
									SwTableLine *pUpper ) const
{
	SwTableBox *pBox;

	if( pTopTable->pBox1 &&
		pTopTable->pBox1->GetSttNd() == pStNd )
	{
		// wenn der StartNode dem StartNode der initial angelegten Box
		// entspricht nehmen wir diese Box
		pBox = pTopTable->pBox1;
		pBox->SetUpper( pUpper );
		pTopTable->pBox1 = 0;
	}
	else
		pBox = new SwTableBox( pBoxFmt, *pStNd, pUpper );

	return pBox;
}


static void ResetLineFrmFmtAttrs( SwFrmFmt *pFrmFmt )
{
    pFrmFmt->ResetFmtAttr( RES_FRM_SIZE );
    pFrmFmt->ResetFmtAttr( RES_BACKGROUND );
	SwTableLine *pLine;
	if( this==pTopTable && !pUpper && 0==nTopRow )
		pLine = (pSwTable->GetTabLines())[0];
	else
		pLine = new SwTableLine( pLineFrmFmtNoHeight ? pLineFrmFmtNoHeight
													 : pLineFmt,
								 0, pUpper );

	HTMLTableRow *pTopRow = (*pRows)[nTopRow];
	sal_uInt16 nRowHeight = pTopRow->GetHeight();
	const SvxBrushItem *pBGBrushItem = 0;
#ifndef FIX56334
	if( this == pTopTable || nTopRow>0 || nBottomRow<nRows )
	{
#ifndef FIX56334
	}
#endif
	if( nTopRow==nBottomRow-1 && (nRowHeight || pBGBrushItem) )
	{
		SwTableLineFmt *pFrmFmt = (SwTableLineFmt*)pLine->ClaimFrmFmt();
		ResetLineFrmFmtAttrs( pFrmFmt );

		if( nRowHeight )
		{
			// Tabellenhoehe einstellen. Da es sich um eine
			// Mindesthoehe handelt, kann sie genauso wie in
			// Netscape berechnet werden, also ohne Beruecksichtigung
			// der tatsaechlichen Umrandungsbreite.
			nRowHeight += GetTopCellSpace( nTopRow, 1, sal_False ) +
					   GetBottomCellSpace( nTopRow, 1, sal_False );

            pFrmFmt->SetFmtAttr( SwFmtFrmSize( ATT_MIN_SIZE, 0, nRowHeight ) );
		}

		if( pBGBrushItem )
		{
            pFrmFmt->SetFmtAttr( *pBGBrushItem );
		}
		sal_uInt16 nCol = nStartCol;
		sal_uInt16 nSplitCol = nRightCol;
		sal_Bool bSplitted = sal_False;
		while( !bSplitted )
		{
			ASSERT( nCol < nRightCol, "Zu weit gelaufen" );

			HTMLTableCell *pCell = GetCell(nTopRow,nCol);
    		const sal_Bool bSplit = 1 == pCell->GetColSpan();

#ifdef DBG_UTIL
			if( nCol == nRightCol-1 )
			{
				ASSERT( bSplit, "Split-Flag falsch" );
			}
#endif
            if( bSplit )
			{
				SwTableBox* pBox = 0;
                HTMLTableCell *pCell2 = GetCell( nTopRow, nStartCol );
                if( pCell2->GetColSpan() == (nCol+1-nStartCol) )
				{
                    // Die HTML-Tabellen-Zellen bilden genau eine Box.
					// Dann muss hinter der Box gesplittet werden
					nSplitCol = nCol + 1;

                    long nBoxRowSpan = pCell2->GetRowSpan();
                    if ( !pCell2->GetContents() || pCell2->IsCovered() )
                    {
                        if ( pCell2->IsCovered() )
                            nBoxRowSpan = -1 * nBoxRowSpan;

                        const SwStartNode* pPrevStartNd =
							GetPrevBoxStartNode( nTopRow, nStartCol );
						HTMLTableCnts *pCnts = new HTMLTableCnts(
                            pParser->InsertTableSection(pPrevStartNd) );
						SwHTMLTableLayoutCnts *pCntsLayoutInfo =
							pCnts->CreateLayoutInfo();

                        pCell2->SetContents( pCnts );
						SwHTMLTableLayoutCell *pCurrCell = pLayoutInfo->GetCell( nTopRow, nStartCol );
                        pCurrCell->SetContents( pCntsLayoutInfo );
                        if( nBoxRowSpan < 0 )
                            pCurrCell->SetRowSpan( 0 );

					}

                    pBox = MakeTableBox( pLine, pCell2->GetContents(),
										 nTopRow, nStartCol,
										 nBottomRow, nSplitCol );

	sal_uInt16 nInhLeftBorderWidth = 0;
	sal_uInt16 nInhRightBorderWidth = 0;

	if( nCol+nColSpan==pParent->nCols && pParent->bRightBorder )
	{
		bInhRightBorder = sal_True;	// erstmal nur merken
		aInhRightBorderLine = pParent->aRightBorderLine;
		nInhRightBorderWidth =
			GetBorderWidth( aInhRightBorderLine, sal_True ) + MIN_BORDER_DIST;
	}

	if( ((*pParent->pColumns)[nCol])->bLeftBorder )
	{
		bInhLeftBorder = sal_True;	// erstmal nur merken
		aInhLeftBorderLine = 0==nCol ? pParent->aLeftBorderLine
									 : pParent->aBorderLine;
		nInhLeftBorderWidth =
			GetBorderWidth( aInhLeftBorderLine, sal_True ) + MIN_BORDER_DIST;
	}

	if( !bInhLeftBorder && (bFillerTopBorder || bFillerBottomBorder) )
		nInhLeftBorderWidth = 2 * MIN_BORDER_DIST;
	if( !bInhRightBorder && (bFillerTopBorder || bFillerBottomBorder) )
		nInhRightBorderWidth = 2 * MIN_BORDER_DIST;
	pLayoutInfo->SetInhBorderWidths( nInhLeftBorderWidth,
									 nInhRightBorderWidth );

	bRightAlwd = ( pParent->bRightAlwd &&
				  (nCol+nColSpan==pParent->nCols ||
				   !((*pParent->pColumns)[nCol+nColSpan])->bLeftBorder) );
}

void HTMLTable::SetBorders()
{
	sal_uInt16 i;
	for( i=1; i<nCols; i++ )
		if( HTML_TR_ALL==eRules || HTML_TR_COLS==eRules ||
			((HTML_TR_ROWS==eRules || HTML_TR_GROUPS==eRules) &&
			 ((*pColumns)[i-1])->IsEndOfGroup()) )
			((*pColumns)[i])->bLeftBorder = sal_True;


	bBordersSet = sal_True;
}

sal_uInt16 HTMLTable::GetBorderWidth( const SvxBorderLine& rBLine,
								  sal_Bool bWithDistance ) const
{
	sal_uInt16 nBorderWidth = rBLine.GetOutWidth() + rBLine.GetInWidth() +
					rBLine.GetDistance();
	if( bWithDistance )
	{
		if( nCellPadding )
            nBorderWidth = nBorderWidth + nCellPadding;
		else if( nBorderWidth )
            nBorderWidth = nBorderWidth + MIN_BORDER_DIST;
	}

	return nBorderWidth;
}





sal_Int16 HTMLTable::GetInheritedVertOri() const
{
    // text::VertOrientation::TOP ist der default!
    sal_Int16 eVOri = ((*pRows)[nCurRow])->GetVertOri();
    if( text::VertOrientation::TOP==eVOri && nCurCol<nCols )
		eVOri = ((*pColumns)[nCurCol])->GetVertOri();
    if( text::VertOrientation::TOP==eVOri )
		eVOri = eVertOri;

    ASSERT( eVertOri != text::VertOrientation::TOP, "text::VertOrientation::TOP is not allowed!" );
	return eVOri;
}

void HTMLTable::InsertCell( HTMLTableCnts *pCnts,
							sal_uInt16 nRowSpan, sal_uInt16 nColSpan,
							sal_uInt16 nCellWidth, sal_Bool bRelWidth, sal_uInt16 nCellHeight,
                            sal_Int16 eVertOrient, SvxBrushItem *pBGBrushItem,
							sal_Bool bHasNumFmt, sal_uInt32 nNumFmt,
                            sal_Bool bHasValue, double nValue, sal_Bool bNoWrap )
{
	if( !nRowSpan || (sal_uInt32)nCurRow + nRowSpan > USHRT_MAX )
		nRowSpan = 1;

	if( !nColSpan || (sal_uInt32)nCurCol + nColSpan > USHRT_MAX )
		nColSpan = 1;

	sal_uInt16 nColsReq = nCurCol + nColSpan;		// benoetigte Spalten
	sal_uInt16 nRowsReq = nCurRow + nRowSpan;		// benoetigte Zeilen
	sal_uInt16 i, j;


	// Testen, ob eine Ueberschneidung vorliegt und diese
	// gegebenenfalls beseitigen
	sal_uInt16 nSpanedCols = 0;
	if( nCurRow>0 )
	{
		HTMLTableRow *pCurRow = (*pRows)[nCurRow];
		for( i=nCurCol; i<nColsReq; i++ )
		{
			HTMLTableCell *pCell = pCurRow->GetCell(i);
			if( pCell->GetContents() )
			{
				// Der Inhalt reicht von einer weiter oben stehenden Zelle
				// hier herein. Inhalt und Farbe der Zelle sind deshalb in
				// jedem Fall noch dort verankert und koennen deshalb
				// ueberschrieben werden bzw. von ProtectRowSpan geloescht
				// (Inhalt) oder kopiert (Farbe) werden.
				nSpanedCols = i + pCell->GetColSpan();
				FixRowSpan( nCurRow-1, i, pCell->GetContents() );
				if( pCell->GetRowSpan() > nRowSpan )
					ProtectRowSpan( nRowsReq, i,
									pCell->GetRowSpan()-nRowSpan );
			}
		}
		for( i=nColsReq; i<nSpanedCols; i++ )
		{
			// Auch diese Inhalte sind in jedem Fall nicht in der Zeile
			// darueber verankert.
			HTMLTableCell *pCell = pCurRow->GetCell(i);
			FixRowSpan( nCurRow-1, i, pCell->GetContents() );
			ProtectRowSpan( nCurRow, i, pCell->GetRowSpan() );
		}
	}

    // Fill the cells
    for( i=nColSpan; i>0; i-- )
    {
        for( j=nRowSpan; j>0; j-- )
        {
            const bool bCovered = i != nColSpan || j != nRowSpan;
            GetCell( nRowsReq-j, nColsReq-i )
                ->Set( pCnts, j, i, eVertOrient, pBGBrushItem,
                       bHasNumFmt, nNumFmt, bHasValue, nValue, bNoWrap, bCovered );
        }
    }

	Size aTwipSz( bRelWidth ? 0 : nCellWidth, nCellHeight );
	if( (aTwipSz.Width() || aTwipSz.Height()) && Application::GetDefaultDevice() )
	{
		aTwipSz = Application::GetDefaultDevice()
					->PixelToLogic( aTwipSz, MapMode( MAP_TWIP ) );
	}

	// die Breite nur in die erste Zelle setzen!
	if( nCellWidth )
	{
		sal_uInt16 nTmp = bRelWidth ? nCellWidth : (sal_uInt16)aTwipSz.Width();
		GetCell( nCurRow, nCurCol )->SetWidth( nTmp, bRelWidth );
	}

	// Ausserdem noch die Hoehe merken
	if( nCellHeight && 1==nRowSpan )
	{
		if( nCellHeight < MINLAY )
			nCellHeight = MINLAY;
		((*pRows)[nCurRow])->SetHeight( (sal_uInt16)aTwipSz.Height() );
	}

	// den Spaltenzaehler hinter die neuen Zellen setzen
	nCurCol = nColsReq;
	if( nSpanedCols > nCurCol )
		nCurCol = nSpanedCols;

	// und die naechste freie Zelle suchen
	while( nCurCol<nCols && GetCell(nCurRow,nCurCol)->IsUsed() )
		nCurCol++;
}

inline void HTMLTable::CloseSection( sal_Bool bHead )
{
	// die vorhergehende Section beenden, falls es schon eine Zeile gibt
	ASSERT( nCurRow<=nRows, "ungueltige aktuelle Zeile" );
	if( nCurRow>0 && nCurRow<=nRows )
		((*pRows)[nCurRow-1])->SetEndOfGroup();
	if( bHead /*&& nCurRow==1*/ )
//		bHeadlineRepeat = sal_True;
		nHeadlineRepeat = nCurRow;
}

void HTMLTable::OpenRow( SvxAdjust eAdjust, sal_Int16 eVertOrient,
						 SvxBrushItem *pBGBrushItem )
{
	sal_uInt16 nRowsReq = nCurRow+1;	// Anzahl benoetigter Zeilen;

	// die naechste Zeile anlegen, falls sie nicht schon da ist
	if( nRows<nRowsReq )
	{
		for( sal_uInt16 i=nRows; i<nRowsReq; i++ )
			pRows->Insert( new HTMLTableRow(nCols), pRows->Count() );
		nRows = nRowsReq;
		ASSERT( nRows==pRows->Count(),
				"Zeilenzahl in OpenRow stimmt nicht" );
	}

	HTMLTableRow *pCurRow = ((*pRows)[nCurRow]);
	pCurRow->SetAdjust( eAdjust );
	pCurRow->SetVertOri( eVertOrient );
	if( pBGBrushItem )
		((*pRows)[nCurRow])->SetBGBrush( pBGBrushItem );

	// den Spaltenzaehler wieder an den Anfang setzen
	nCurCol=0;

	// und die naechste freie Zelle suchen
	while( nCurCol<nCols && GetCell(nCurRow,nCurCol)->IsUsed() )
		nCurCol++;
}

void HTMLTable::CloseRow( sal_Bool bEmpty )
{
	ASSERT( nCurRow<nRows, "aktuelle Zeile hinter dem Tabellenende" );


	nCurRow++;
}

inline void HTMLTable::CloseColGroup( sal_uInt16 nSpan, sal_uInt16 _nWidth,
									  sal_Bool bRelWidth, SvxAdjust eAdjust,
                                      sal_Int16 eVertOrient )
{
	if( nSpan )
		InsertCol( nSpan, _nWidth, bRelWidth, eAdjust, eVertOrient );

    // --> OD, MIB 2004-11-08 #i35143# - no columns, if rows already exist.
    if ( nRows > 0 )
        return;
    // <--

	sal_uInt16 i;

	if( !nSpan )
		nSpan = 1;

	sal_uInt16 nColsReq = nCurCol + nSpan;		// benoetigte Spalten

	if( nCols < nColsReq )
	{
		for( i=nCols; i<nColsReq; i++ )
			pColumns->Insert( new HTMLTableColumn, pColumns->Count() );
		nCols = nColsReq;
	}

	Size aTwipSz( bRelWidth ? 0 : nColWidth, 0 );
	if( aTwipSz.Width() && Application::GetDefaultDevice() )
	{
		aTwipSz = Application::GetDefaultDevice()
					->PixelToLogic( aTwipSz, MapMode( MAP_TWIP ) );
	}

	for( i=nCurCol; i<nColsReq; i++ )
	{
		HTMLTableColumn *pCol = (*pColumns)[i];
		sal_uInt16 nTmp = bRelWidth ? nColWidth : (sal_uInt16)aTwipSz.Width();
		pCol->SetWidth( nTmp, bRelWidth );
		pCol->SetAdjust( eAdjust );
		pCol->SetVertOri( eVertOrient );
	}

	bColSpec = sal_True;

	nCurCol = nColsReq;
}


void HTMLTable::CloseTable()
{
	sal_uInt16 i;

	// Die Anzahl der Tabellenzeilen richtet sich nur nach den
	// <TR>-Elementen (d.h. nach nCurRow). Durch ROWSPAN aufgespannte
	// Zeilen hinter Zeile nCurRow muessen wir deshalb loeschen
	// und vor allem aber den ROWSPAN in den darueberliegenden Zeilen
	// anpassen.
	if( nRows>nCurRow )
	{
		HTMLTableRow *pPrevRow = (*pRows)[nCurRow-1];
		HTMLTableCell *pCell;
		for( i=0; i<nCols; i++ )
			if( ( pCell=pPrevRow->GetCell(i), pCell->GetRowSpan() > 1 ) )
			{
				FixRowSpan( nCurRow-1, i, pCell->GetContents() );
				ProtectRowSpan( nCurRow, i, (*pRows)[nCurRow]->GetCell(i)->GetRowSpan() );
			}
		for( i=nRows-1; i>=nCurRow; i-- )
			pRows->DeleteAndDestroy(i);
		nRows = nCurRow;
	}

	// falls die Tabelle keine Spalte hat, muessen wir eine hinzufuegen
	if( 0==nCols )
	{
		pColumns->Insert( new HTMLTableColumn, pColumns->Count() );
		for( i=0; i<nRows; i++ )
			((*pRows)[i])->Expand(1);
		nCols = 1;
		nFilledCols = 1;
	}

	// falls die Tabelle keine Zeile hat, muessen wir eine hinzufuegen
	if( 0==nRows )
	{
		pRows->Insert( new HTMLTableRow(nCols), pRows->Count() );
		nRows = 1;
		nCurRow = 1;
	}

	if( nFilledCols < nCols )
	{
		pColumns->DeleteAndDestroy( nFilledCols, nCols-nFilledCols );
		for( i=0; i<nRows; i++ )
			((*pRows)[i])->Shrink( nFilledCols );
		nCols = nFilledCols;
	}
}

void HTMLTable::_MakeTable( SwTableBox *pBox )
{
	SwTableLines& rLines = (pBox ? pBox->GetTabLines()
								 : ((SwTable *)pSwTable)->GetTabLines() );

	// jetzt geht's richtig los ...

	for( sal_uInt16 i=0; i<nRows; i++ )
	{
		SwTableLine *pLine = MakeTableLine( pBox, i, 0, i+1, nCols );
		if( pBox || i > 0 )
			rLines.C40_INSERT( SwTableLine, pLine, rLines.Count() );
	}
}

/* Wie werden Tabellen ausgerichtet?

erste Zeile: ohne Absatz-Einzuege
zweite Zeile: mit Absatz-Einzuegen

ALIGN=			LEFT		  	RIGHT			CENTER		  	-
-------------------------------------------------------------------------
xxx bei Tabellen mit WIDTH=nn% ist die Prozent-Angabe von Bedeutung:
xxx nn = 100        text::HoriOrientation::FULL       text::HoriOrientation::FULL       text::HoriOrientation::FULL       text::HoriOrientation::FULL %
xxx             text::HoriOrientation::NONE       text::HoriOrientation::NONE       text::HoriOrientation::NONE %     text::HoriOrientation::NONE %
xxx nn < 100        Rahmen F        Rahmen F        text::HoriOrientation::CENTER %   text::HoriOrientation::LEFT %
xxx             Rahmen F        Rahmen F        text::HoriOrientation::CENTER %   text::HoriOrientation::NONE %

bei Tabellen mit WIDTH=nn% ist die Prozent-Angabe von Bedeutung:
nn = 100        text::HoriOrientation::LEFT       text::HoriOrientation::RIGHT      text::HoriOrientation::CENTER %   text::HoriOrientation::LEFT %
                text::HoriOrientation::LEFT_AND   text::HoriOrientation::RIGHT      text::HoriOrientation::CENTER %   text::HoriOrientation::LEFT_AND %
nn < 100        Rahmen F        Rahmen F        text::HoriOrientation::CENTER %   text::HoriOrientation::LEFT %
                Rahmen F        Rahmen F        text::HoriOrientation::CENTER %   text::HoriOrientation::NONE %

sonst die berechnete Breite w
w = avail*      text::HoriOrientation::LEFT       text::HoriOrientation::RIGHT      text::HoriOrientation::CENTER     text::HoriOrientation::LEFT
                HORI_LEDT_AND   text::HoriOrientation::RIGHT      text::HoriOrientation::CENTER     text::HoriOrientation::LEFT_AND
w < avail       Rahmen L        Rahmen L        text::HoriOrientation::CENTER     text::HoriOrientation::LEFT
                Rahmen L        Rahmen L        text::HoriOrientation::CENTER     text::HoriOrientation::NONE

xxx *) wenn fuer die Tabelle keine Groesse angegeben wurde, wird immer
xxx   text::HoriOrientation::FULL genommen

*/

void HTMLTable::MakeTable( SwTableBox *pBox, sal_uInt16 nAbsAvail,
						   sal_uInt16 nRelAvail, sal_uInt16 nAbsLeftSpace,
						   sal_uInt16 nAbsRightSpace, sal_uInt16 nInhAbsSpace )
{
	ASSERT( nRows>0 && nCols>0 && nCurRow==nRows,
			"Wurde CloseTable nicht aufgerufen?" );

	ASSERT( (pLayoutInfo==0) == (this==pTopTable),
			"Top-Tabelle hat keine Layout-Info oder umgekehrt" );

	if( this==pTopTable )
	{
		// die linke und rechte Umrandung der Tabelle kann jetzt endgueltig
		// festgelegt werden
		if( pLayoutInfo->GetRelRightFill() == 0 )
		{
			if( !bRightBorder )
			{
				// linke Umrandung von auesserer Tabelle uebernehmen
				if( bInhRightBorder )
				{
					bRightBorder = sal_True;
					aRightBorderLine = aInhRightBorderLine;
				}
			}
			else
			{
				// Umrandung nur setzen, wenn es erlaubt ist
				bRightBorder = bRightAlwd;
			}
		}

		if( pLayoutInfo->GetRelLeftFill() == 0 &&
			!((*pColumns)[0])->bLeftBorder &&
			bInhLeftBorder )
		{
        sal_Int16 eHoriOri;
		if( bForceFrame )
		{
			// Die Tabelle soll in einen Rahmen und ist auch schmaler
			// als der verfuegbare Platz und nicht 100% breit.
			// Dann kommt sie in einen Rahmen
            eHoriOri = bPrcWidth ? text::HoriOrientation::FULL : text::HoriOrientation::LEFT;
		}
		else switch( eTableAdjust )
		{
			// Die Tabelle passt entweder auf die Seite, soll aber in keinen
			// Rahmen oder sie ist Breiter als die Seite und soll deshalb
			// in keinen Rahmen

		case SVX_ADJUST_RIGHT:
			// in rechtsbuendigen Tabellen kann nicht auf den rechten
			// Rand Ruecksicht genommen werden
            eHoriOri = text::HoriOrientation::RIGHT;
			break;
		case SVX_ADJUST_CENTER:
			// zentrierte Tabellen nehmen keine Ruecksicht auf Raender!
            eHoriOri = text::HoriOrientation::CENTER;
			break;
		case SVX_ADJUST_LEFT:
		default:
			// linksbuendige Tabellen nehmen nur auf den linken Rand
			// Ruecksicht
            eHoriOri = nLeftMargin ? text::HoriOrientation::LEFT_AND_WIDTH : text::HoriOrientation::LEFT;
			break;
		}

		// das Tabellenform holen und anpassen
		SwFrmFmt *pFrmFmt = pSwTable->GetFrmFmt();
        pFrmFmt->SetFmtAttr( SwFmtHoriOrient(0,eHoriOri) );
        if( text::HoriOrientation::LEFT_AND_WIDTH==eHoriOri )
		{
			ASSERT( nLeftMargin || nRightMargin,
					"Da gibt's wohl noch Reste von relativen Breiten" );

			// The right margin will be ignored anyway.
			SvxLRSpaceItem aLRItem( pSwTable->GetFrmFmt()->GetLRSpace() );
			aLRItem.SetLeft( nLeftMargin );
			aLRItem.SetRight( nRightMargin );
            pFrmFmt->SetFmtAttr( aLRItem );
		}

        if( bPrcWidth && text::HoriOrientation::FULL!=eHoriOri )
		{
			pFrmFmt->LockModify();
			SwFmtFrmSize aFrmSize( pFrmFmt->GetFrmSize() );
			aFrmSize.SetWidthPercent( (sal_uInt8)nWidth );
            pFrmFmt->SetFmtAttr( aFrmSize );
			pFrmFmt->UnlockModify();
		}
	}

	// die Default Line- und Box-Formate holen
	if( this==pTopTable )
	{
		// die erste Box merken und aus der ersten Zeile ausketten
		SwTableLine *pLine1 = (pSwTable->GetTabLines())[0];
		pBox1 = (pLine1->GetTabBoxes())[0];
		pLine1->GetTabBoxes().Remove(0);

		pLineFmt = (SwTableLineFmt*)pLine1->GetFrmFmt();
		pBoxFmt = (SwTableBoxFmt*)pBox1->GetFrmFmt();
	}
	else
	{
		pLineFmt = (SwTableLineFmt*)pTopTable->pLineFmt;
		pBoxFmt = (SwTableBoxFmt*)pTopTable->pBoxFmt;
	}

	// ggf. muessen fuer Tabellen in Tabellen "Filler"-Zellen eingefuegt
	// werden
	if( this != pTopTable &&
		( pLayoutInfo->GetRelLeftFill() > 0  ||
		  pLayoutInfo->GetRelRightFill() > 0 ) )
	{
		ASSERT( pBox, "kein TableBox fuer Tabelle in Tabelle" );

		SwTableLines& rLines = pBox->GetTabLines();

		// dazu brauchen wir erstmal ein eine neue Table-Line in der Box
		SwTableLine *pLine =
			new SwTableLine( pLineFrmFmtNoHeight ? pLineFrmFmtNoHeight
												 : pLineFmt, 0, pBox );
		rLines.C40_INSERT( SwTableLine, pLine, rLines.Count() );

		// Sicherstellen, dass wie ein Format ohne Hoehe erwischt haben
		if( !pLineFrmFmtNoHeight )
		{
			// sonst muessen wir die Hoehe aus dem Attribut entfernen
			// und koennen uns das Format merken
			pLineFrmFmtNoHeight = (SwTableLineFmt*)pLine->ClaimFrmFmt();

			ResetLineFrmFmtAttrs( pLineFrmFmtNoHeight );
		}

		SwTableBoxes& rBoxes = pLine->GetTabBoxes();
		SwTableBox *pNewBox;

		// ggf. links eine Zelle einfuegen
		if( pLayoutInfo->GetRelLeftFill() > 0 )
		{
			// pPrevStNd ist der Vorgaenger-Start-Node der Tabelle. Den
			// "Filler"-Node fuegen wir einfach dahinter ein ...
			pPrevStNd = pParser->InsertTableSection( pPrevStNd );

			pNewBox = NewTableBox( pPrevStNd, pLine );
			rBoxes.C40_INSERT( SwTableBox, pNewBox, rBoxes.Count() );
			FixFillerFrameFmt( pNewBox, sal_False );
			pLayoutInfo->SetLeftFillerBox( pNewBox );
		}

		// jetzt die Tabelle bearbeiten
		pNewBox = new SwTableBox( pBoxFmt, 0, pLine );
		rBoxes.C40_INSERT( SwTableBox, pNewBox, rBoxes.Count() );

		SwFrmFmt *pFrmFmt = pNewBox->ClaimFrmFmt();
        pFrmFmt->ResetFmtAttr( RES_BOX );
        pFrmFmt->ResetFmtAttr( RES_BACKGROUND );
        pFrmFmt->ResetFmtAttr( RES_VERT_ORIENT );
        pFrmFmt->ResetFmtAttr( RES_BOXATR_FORMAT );


		_MakeTable( pNewBox );

		// und noch ggf. rechts eine Zelle einfuegen
		if( pLayoutInfo->GetRelRightFill() > 0 )
		{
			const SwStartNode *pStNd =
				GetPrevBoxStartNode( USHRT_MAX, USHRT_MAX );
			pStNd = pParser->InsertTableSection( pStNd );

			pNewBox = NewTableBox( pStNd, pLine );
		_MakeTable( pBox );
	}

	// zum Schluss fuehren wir noch eine Garbage-Collection fuer die
	// Top-Level-Tabelle durch
	if( this==pTopTable )
	{
		if( 1==nRows && nHeight && 1==pSwTable->GetTabLines().Count() )
		{
			// Hoehe einer einzeiligen Tabelle als Mindesthoehe der
			// Zeile setzen. (War mal fixe Hoehe, aber das gibt manchmal
			// Probleme (fix #34972#) und ist auch nicht Netscape 4.0
			// konform
			nHeight = pParser->ToTwips( nHeight );
			if( nHeight < MINLAY )
				nHeight = MINLAY;

			(pSwTable->GetTabLines())[0]->ClaimFrmFmt();
			(pSwTable->GetTabLines())[0]->GetFrmFmt()
                ->SetFmtAttr( SwFmtFrmSize( ATT_MIN_SIZE, 0, nHeight ) );
		}

		if( GetBGBrush() )
            pSwTable->GetFrmFmt()->SetFmtAttr( *GetBGBrush() );

        ((SwTable *)pSwTable)->SetRowsToRepeat( static_cast< sal_uInt16 >(nHeadlineRepeat) );
		((SwTable *)pSwTable)->GCLines();

		sal_Bool bIsInFlyFrame = pContext && pContext->GetFrmFmt();
		if( bIsInFlyFrame && !nWidth )
		{
			SvxAdjust eTblAdjust = GetTableAdjust(sal_False);
			if( eTblAdjust != SVX_ADJUST_LEFT &&
				eTblAdjust != SVX_ADJUST_RIGHT )
			{
				// Wenn eine Tabelle ohne Breitenangabe nicht links oder
				// rechts umflossen werden soll, dann stacken wir sie
				// in einem Rahmen mit 100%-Breite, damit ihre Groesse
				// angepasst wird. Der Rahmen darf nicht angepasst werden.
				ASSERT( HasToFly(), "Warum ist die Tabelle in einem Rahmen?" );
				sal_uInt32 nMin = pLayoutInfo->GetMin();
				if( nMin > USHRT_MAX )
					nMin = USHRT_MAX;
				SwFmtFrmSize aFlyFrmSize( ATT_VAR_SIZE, (SwTwips)nMin, MINLAY );
				aFlyFrmSize.SetWidthPercent( 100 );
                pContext->GetFrmFmt()->SetFmtAttr( aFlyFrmSize );
				bIsInFlyFrame = sal_False;
			}
			else
			{
				// Links und rechts ausgerichtete Tabellen ohne Breite
				// duerfen leider nicht in der Breite angepasst werden, denn
				// sie wuerden nur schrumpfen aber nie wachsen.
				pLayoutInfo->SetMustNotRecalc( sal_True );
				if( pContext->GetFrmFmt()->GetAnchor().GetCntntAnchor()
					->nNode.GetNode().FindTableNode() )
				{
					sal_uInt32 nMax = pLayoutInfo->GetMax();
					if( nMax > USHRT_MAX )
						nMax = USHRT_MAX;
					SwFmtFrmSize aFlyFrmSize( ATT_VAR_SIZE, (SwTwips)nMax, MINLAY );
                    pContext->GetFrmFmt()->SetFmtAttr( aFlyFrmSize );
					bIsInFlyFrame = sal_False;
				}
				else
				{
	pPrevStNd = pStNd;
	pSwTable = pSwTab;
	pContext = pCntxt;

	nLeftMargin = nLeft;
	nRightMargin = nRight;

	bForceFrame = bFrcFrame;
}

void HTMLTable::RegisterDrawObject( SdrObject *pObj, sal_uInt8 nPrcWidth )
{
	if( !pResizeDrawObjs )
		pResizeDrawObjs = new SdrObjects;
	pResizeDrawObjs->C40_INSERT( SdrObject, pObj, pResizeDrawObjs->Count() );

	if( !pDrawObjPrcWidths )
		pDrawObjPrcWidths = new SvUShorts;
	pDrawObjPrcWidths->Insert( nCurRow, pDrawObjPrcWidths->Count() );
	pDrawObjPrcWidths->Insert( nCurCol, pDrawObjPrcWidths->Count() );
	pDrawObjPrcWidths->Insert( (sal_uInt16)nPrcWidth, pDrawObjPrcWidths->Count() );
}

void HTMLTable::MakeParentContents()
{
	if( !GetContext() && !HasParentSection() )
	{
		SetParentContents(
			pParser->InsertTableContents( GetIsParentHeader() ) );

		SetHasParentSection( sal_True );
	}
}

_HTMLTableContext::~_HTMLTableContext()
{
	delete pPos;
}

void _HTMLTableContext::SavePREListingXMP( SwHTMLParser& rParser )
{
	bRestartPRE = rParser.IsReadPRE();
	bRestartXMP = rParser.IsReadXMP();
	bRestartListing = rParser.IsReadListing();
	rParser.FinishPREListingXMP();
}

void _HTMLTableContext::RestorePREListingXMP( SwHTMLParser& rParser )
{
	rParser.FinishPREListingXMP();

	if( bRestartPRE )
		rParser.StartPRE();

	if( bRestartXMP )
		rParser.StartXMP();

	if( bRestartListing )
		rParser.StartListing();
}


const SwStartNode *SwHTMLParser::InsertTableSection
	( const SwStartNode *pPrevStNd )
{
	ASSERT( pPrevStNd, "Start-Node ist NULL" );

	pCSS1Parser->SetTDTagStyles();
	SwTxtFmtColl *pColl = pCSS1Parser->GetTxtCollFromPool( RES_POOLCOLL_TABLE );

	const SwStartNode *pStNd;
	if( pTable && pTable->bFirstCell )
	{
        SwNode *const pNd = & pPam->GetPoint()->nNode.GetNode();
		pNd->GetTxtNode()->ChgFmtColl( pColl );
		pStNd = pNd->FindTableBoxStartNode();
		pTable->bFirstCell = sal_False;
	}
	else
	{
		const SwNode* pNd;
		if( pPrevStNd->IsTableNode() )
			pNd = pPrevStNd;
		else
			pNd = pPrevStNd->EndOfSectionNode();
		SwNodeIndex nIdx( *pNd, 1 );
		pStNd = pDoc->GetNodes().MakeTextSection( nIdx, SwTableBoxStartNode,
												  pColl );
		pTable->IncBoxCount();
	}

	SwCntntNode *pCNd = pDoc->GetNodes()[pStNd->GetIndex()+1] ->GetCntntNode();
    SvxFontHeightItem aFontHeight( 40, 100, RES_CHRATR_FONTSIZE );
	pCNd->SetAttr( aFontHeight );
	aFontHeight.SetWhich( RES_CHRATR_CJK_FONTSIZE );
	pCNd->SetAttr( aFontHeight );
	aFontHeight.SetWhich( RES_CHRATR_CTL_FONTSIZE );
	pCNd->SetAttr( aFontHeight );

	switch( nPoolId )
	{
	case RES_POOLCOLL_TABLE_HDLN:
		pCSS1Parser->SetTHTagStyles();
		break;
	case RES_POOLCOLL_TABLE:
		pCSS1Parser->SetTDTagStyles();
		break;
	}

	SwTxtFmtColl *pColl = pCSS1Parser->GetTxtCollFromPool( nPoolId );

    SwNode *const pNd = & pPam->GetPoint()->nNode.GetNode();
	const SwStartNode *pStNd;
	if( pTable && pTable->bFirstCell )
	{
		pNd->GetTxtNode()->ChgFmtColl( pColl );
		pTable->bFirstCell = sal_False;
		pStNd = pNd->FindTableBoxStartNode();
	}
	else
	{
		SwTableNode *pTblNd = pNd->FindTableNode();
        if( pTblNd->GetTable().GetHTMLTableLayout() )
        { // if there is already a HTMTableLayout, this table is already finished
          // and we have to look for the right table in the environment
            SwTableNode *pOutTbl = pTblNd;
            do {
                pTblNd = pOutTbl;
                pOutTbl = pOutTbl->StartOfSectionNode()->FindTableNode();
            } while( pOutTbl && pTblNd->GetTable().GetHTMLTableLayout() );
        }
		SwNodeIndex aIdx( *pTblNd->EndOfSectionNode() );
		pStNd = pDoc->GetNodes().MakeTextSection( aIdx, SwTableBoxStartNode,
												  pColl );

		pPam->GetPoint()->nNode = pStNd->GetIndex() + 1;
		SwTxtNode *pTxtNd = pPam->GetPoint()->nNode.GetNode().GetTxtNode();
		pPam->GetPoint()->nContent.Assign( pTxtNd, 0 );
		pTable->IncBoxCount();
	}

	return pStNd;
}



xub_StrLen SwHTMLParser::StripTrailingLF()
{
	xub_StrLen nStripped = 0;

	xub_StrLen nLen = pPam->GetPoint()->nContent.GetIndex();
	if( nLen )
	{
		SwTxtNode* pTxtNd = pPam->GetPoint()->nNode.GetNode().GetTxtNode();
		// vorsicht, wenn Kommentare nicht ueberlesen werden!!!
		if( pTxtNd )
		{
			xub_StrLen nPos = nLen;
			xub_StrLen nLFCount = 0;
			while( nPos && '\x0a' == (pTxtNd->GetTxt()).GetChar(--nPos) )
				nLFCount++;

			if( nLFCount )
			{
// MIB 6.6.97: Warum sollte man bei leeren Absaetzen nur ein LF loeschen?
// Das stimmt doch irgendwie nicht ...
//				if( nLFCount == nLen )
//				{
//					// nur Lfs, dann nur ein LF loeschen
//					nLFCount = 1;
//				}
//				else if( nLFCount > 2 )
				if( nLFCount > 2 )
				{
					// Bei Netscape entspricht ein Absatz-Ende zwei LFs
					// (mit einem kommt man in die naechste Zeile, das
					// zweite erzeugt eine Leerzeile) Diesen Abstand
					// erreichen wie aber schon mit dem unteren
					// Absatz-Abstand. Wenn nach den <BR> ein neuer
					// Absatz aufgemacht wird, wird das Maximum des Abstands,
					// der sich aus den BR und dem P ergibt genommen.
					// Deshalb muessen wir 2 bzw. alle bei weniger
					// als zweien loeschen
					nLFCount = 2;
				}

				nPos = nLen - nLFCount;
				SwIndex nIdx( pTxtNd, nPos );
                pTxtNd->EraseText( nIdx, nLFCount );
				nStripped = nLFCount;
			}
		}
	}

	return nStripped;
}

SvxBrushItem* SwHTMLParser::CreateBrushItem( const Color *pColor,
											 const String& rImageURL,
											 const String& rStyle,
											 const String& rId,
											 const String& rClass )
{
	SvxBrushItem *pBrushItem = 0;

	if( rStyle.Len() || rId.Len() || rClass.Len() )
	{
		SfxItemSet aItemSet( pDoc->GetAttrPool(), RES_BACKGROUND,
												  RES_BACKGROUND );
		SvxCSS1PropertyInfo aPropInfo;

		if( rClass.Len() )
		{
			String aClass( rClass );
			SwCSS1Parser::GetScriptFromClass( aClass );
			SvxCSS1MapEntry *pClass = pCSS1Parser->GetClass( aClass );
			if( pClass )
				aItemSet.Put( pClass->GetItemSet() );
		}

		if( rId.Len() )
		{
			SvxCSS1MapEntry *pId = pCSS1Parser->GetId( rId );
			if( pId )
				aItemSet.Put( pId->GetItemSet() );
		}

		pCSS1Parser->ParseStyleOption( rStyle, aItemSet, aPropInfo );
		const SfxPoolItem *pItem = 0;
		if( SFX_ITEM_SET == aItemSet.GetItemState( RES_BACKGROUND, sal_False,
												   &pItem ) )
		{
			pBrushItem = new SvxBrushItem( *((const SvxBrushItem *)pItem) );
		}
	}

	if( !pBrushItem && (pColor || rImageURL.Len()) )
	{
        pBrushItem = new SvxBrushItem(RES_BACKGROUND);

		if( pColor )
			pBrushItem->SetColor(*pColor);

		if( rImageURL.Len() )
		{
            pBrushItem->SetGraphicLink( URIHelper::SmartRel2Abs( INetURLObject(sBaseURL), rImageURL, Link(), false) );
			pBrushItem->SetGraphicPos( GPOS_TILED );
		}
	}

	return pBrushItem;
}


class _SectionSaveStruct : public SwPendingStackData
{
	sal_uInt16 nBaseFontStMinSave, nFontStMinSave, nFontStHeadStartSave;
	sal_uInt16 nDefListDeepSave, nContextStMinSave, nContextStAttrMinSave;

public:

	HTMLTable *pTable;

	_SectionSaveStruct( SwHTMLParser& rParser );
	virtual ~_SectionSaveStruct();

	sal_uInt16 GetContextStAttrMin() const { return nContextStAttrMinSave; }

	void Restore( SwHTMLParser& rParser );
};

_SectionSaveStruct::_SectionSaveStruct( SwHTMLParser& rParser ) :
	nBaseFontStMinSave(0), nFontStMinSave(0), nFontStHeadStartSave(0),
	nDefListDeepSave(0), nContextStMinSave(0), nContextStAttrMinSave(0),
	pTable( 0 )
{
	// Font-Stacks einfrieren
	nBaseFontStMinSave = rParser.nBaseFontStMin;
	rParser.nBaseFontStMin = rParser.aBaseFontStack.Count();

	nFontStMinSave = rParser.nFontStMin;
	nFontStHeadStartSave = rParser.nFontStHeadStart;
	rParser.nFontStMin = rParser.aFontStack.Count();

	// Kontext-Stack einfrieren
	nContextStMinSave = rParser.nContextStMin;
	nContextStAttrMinSave = rParser.nContextStAttrMin;
	rParser.nContextStMin = rParser.aContexts.Count();
	rParser.nContextStAttrMin = rParser.nContextStMin;

	// und noch ein paar Zaehler retten
	nDefListDeepSave = rParser.nDefListDeep;
	rParser.nDefListDeep = 0;
}

_SectionSaveStruct::~_SectionSaveStruct()
{}

void _SectionSaveStruct::Restore( SwHTMLParser& rParser )
{
	// Font-Stacks wieder auftauen
	sal_uInt16 nMin = rParser.nBaseFontStMin;
	if( rParser.aBaseFontStack.Count() > nMin )
		rParser.aBaseFontStack.Remove( nMin,
								rParser.aBaseFontStack.Count() - nMin );
	rParser.nBaseFontStMin = nBaseFontStMinSave;


	nMin = rParser.nFontStMin;
	if( rParser.aFontStack.Count() > nMin )
		rParser.aFontStack.Remove( nMin,
							rParser.aFontStack.Count() - nMin );
	rParser.nFontStMin = nFontStMinSave;
	rParser.nFontStHeadStart = nFontStHeadStartSave;

	// Der Kontext-Stack muss schon aufgeraeumt sein!
	ASSERT( rParser.aContexts.Count() == rParser.nContextStMin &&
			rParser.aContexts.Count() == rParser.nContextStAttrMin,
			"Der Kontext-Stack wurde nicht aufgeraeumt" );
	rParser.nContextStMin = nContextStMinSave;
	rParser.nContextStAttrMin = nContextStAttrMinSave;

	// und noch ein paar Zaehler rekonstruieren
	rParser.nDefListDeep = nDefListDeepSave;

	// und ein paar Flags zuruecksetzen
	rParser.bNoParSpace = sal_False;
	rParser.nOpenParaToken = 0;

	if( rParser.aParaAttrs.Count() )
		rParser.aParaAttrs.Remove( 0, rParser.aParaAttrs.Count() );
}




_CellSaveStruct::_CellSaveStruct( SwHTMLParser& rParser, HTMLTable *pCurTable,
								  sal_Bool bHd, sal_Bool bReadOpt ) :
	_SectionSaveStruct( rParser ),
	pCnts( 0 ),
	pCurrCnts( 0 ),
	pNoBreakEndParaIdx( 0 ),
	nValue( 0.0 ),
	nNumFmt( 0 ),
	nRowSpan( 1 ),
	nColSpan( 1 ),
	nWidth( 0 ),
	nHeight( 0 ),
	nNoBreakEndCntntPos( 0 ),
	eAdjust( pCurTable->GetInheritedAdjust() ),
	eVertOri( pCurTable->GetInheritedVertOri() ),
	bHead( bHd ),
	bPrcWidth( sal_False ),
	bHasNumFmt( sal_False ),
	bHasValue( sal_False ),
	bBGColor( sal_False ),
	bNoWrap( sal_False ),
	bNoBreak( sal_False )
{

	if( bHasNumFmt )
	{
		LanguageType eLang;
		nValue = rParser.GetTableDataOptionsValNum(
							nNumFmt, eLang, aValue, aNumFmt,
							*rParser.pDoc->GetNumberFormatter() );
	}

    // einen neuen Kontext anlegen, aber das drawing::Alignment-Attribut
	// nicht dort verankern, weil es noch gar keine Section gibt, in der
	// es gibt.
	sal_uInt16 nToken, nColl;
	if( bHead )
	{
		nToken = HTML_TABLEHEADER_ON;
		nColl = RES_POOLCOLL_TABLE_HDLN;
	}
	else
	{
		nToken = HTML_TABLEDATA_ON;
		nColl = RES_POOLCOLL_TABLE;
	}
	_HTMLAttrContext *pCntxt = new _HTMLAttrContext( nToken, nColl, aEmptyStr, sal_True );
	if( SVX_ADJUST_END != eAdjust )
        rParser.InsertAttr( &rParser.aAttrTab.pAdjust, SvxAdjustItem(eAdjust, RES_PARATR_ADJUST),
							pCntxt );

	if( rParser.HasStyleOptions( aStyle, aId, aClass, &aLang, &aDir ) )
	{
		SfxItemSet aItemSet( rParser.pDoc->GetAttrPool(),
							 rParser.pCSS1Parser->GetWhichMap() );
		SvxCSS1PropertyInfo aPropInfo;

		if( rParser.ParseStyleOptions( aStyle, aId, aClass, aItemSet,
									   aPropInfo, &aLang, &aDir ) )
			rParser.InsertAttrs( aItemSet, aPropInfo, pCntxt );
	}

	rParser.SplitPREListingXMP( pCntxt );

	rParser.PushContext( pCntxt );
}

_CellSaveStruct::~_CellSaveStruct()
{
	delete pNoBreakEndParaIdx;
}

void _CellSaveStruct::AddContents( HTMLTableCnts *pNewCnts )
{
	if( pCnts )
		pCnts->Add( pNewCnts );
	else
		pCnts = pNewCnts;

	pCurrCnts = pNewCnts;
}

void _CellSaveStruct::InsertCell( SwHTMLParser& rParser,
								  HTMLTable *pCurTable )
{
#ifdef DBG_UTIL
	// Die Attribute muessen schon beim Auefrauemen des Kontext-Stacks
	// entfernt worden sein, sonst ist etwas schiefgelaufen. Das
	// Checken wir mal eben ...
	// MIB 8.1.98: Wenn ausserhalb einer Zelle Attribute geoeffnet
	// wurden stehen diese noch in der Attribut-Tabelle und werden erst
	// ganz zum Schluss durch die CleanContext-Aufrufe in BuildTable
	// geloescht. Damit es in diesem Fall keine Asserts gibt findet dann
	// keine Ueberpruefung statt. Erkennen tut man diesen Fall an
	// nContextStAttrMin: Der gemerkte Wert nContextStAttrMinSave ist der
	// Wert, den nContextStAttrMin beim Start der Tabelle hatte. Und
	// der aktuelle Wert von nContextStAttrMin entspricht der Anzahl der
	// Kontexte, die beim Start der Zelle vorgefunden wurden. Sind beide
	// Werte unterschiedlich, wurden ausserhalb der Zelle Kontexte
	// angelegt und wir ueberpruefen nichts.

	if( rParser.nContextStAttrMin == GetContextStAttrMin() )
	{
		_HTMLAttr** pTbl = (_HTMLAttr**)&rParser.aAttrTab;

		for( sal_uInt16 nCnt = sizeof( _HTMLAttrTable ) / sizeof( _HTMLAttr* );
			nCnt--; ++pTbl )
		{
			ASSERT( !*pTbl, "Die Attribut-Tabelle ist nicht leer" );
		}
	}
#endif

	// jetzt muessen wir noch die Zelle an der aktuellen Position einfuegen
	SvxBrushItem *pBrushItem =
		rParser.CreateBrushItem( bBGColor ? &aBGColor : 0, aBGImage,
								 aStyle, aId, aClass );
	pCurTable->InsertCell( pCnts, nRowSpan, nColSpan, nWidth,
						   bPrcWidth, nHeight, eVertOri, pBrushItem,
						   bHasNumFmt, nNumFmt, bHasValue, nValue,
						   bNoWrap );
	Restore( rParser );
}


void _CellSaveStruct::EndNoBreak( const SwPosition& rPos )
{
	if( bNoBreak )
	{
		delete pNoBreakEndParaIdx;
		pNoBreakEndParaIdx = new SwNodeIndex( rPos.nNode );
		nNoBreakEndCntntPos = rPos.nContent.GetIndex();
		bNoBreak = sal_False;
	}
}

void _CellSaveStruct::CheckNoBreak( const SwPosition& rPos, SwDoc * /*pDoc*/ )
{
	if( pCnts && pCurrCnts==pCnts )
	{
		if( bNoBreak )
		{
			// <NOBR> wurde nicht beendet
			pCnts->SetNoBreak();
		}
		else if( pNoBreakEndParaIdx &&
				 pNoBreakEndParaIdx->GetIndex() == rPos.nNode.GetIndex() )
		{
			if( nNoBreakEndCntntPos == rPos.nContent.GetIndex() )
			{
				// <NOBR> wurde unmittelbar vor dem Zellen-Ende beendet
				pCnts->SetNoBreak();
			}
			else if( nNoBreakEndCntntPos + 1 == rPos.nContent.GetIndex() )
			{
                SwTxtNode const*const pTxtNd(rPos.nNode.GetNode().GetTxtNode());
				if( pTxtNd )
				{
					sal_Unicode cLast =
							pTxtNd->GetTxt().GetChar(nNoBreakEndCntntPos);
					if( ' '==cLast || '\x0a'==cLast )
					{
						// Zwischem dem </NOBR> und dem Zellen-Ende gibt es nur
						// ein Blank oder einen Zeilenumbruch.
						pCnts->SetNoBreak();
					}
				}
			}
		}
	}
}




sal_uInt16 SwHTMLParser::IncGrfsThatResizeTable()
{
	return pTable ? pTable->IncGrfsThatResize() : 0;
}

void SwHTMLParser::RegisterDrawObjectToTable( HTMLTable *pCurTable,
										SdrObject *pObj, sal_uInt8 nPrcWidth )
{
	pCurTable->RegisterDrawObject( pObj, nPrcWidth );
}

void SwHTMLParser::BuildTableCell( HTMLTable *pCurTable, sal_Bool bReadOptions,
								   sal_Bool bHead )
{
	if( !IsParserWorking() && !pPendStack )
		return;

	_CellSaveStruct* pSaveStruct;

	int nToken = 0;
	sal_Bool bPending = sal_False;
	if( pPendStack )
	{
		pSaveStruct = (_CellSaveStruct*)pPendStack->pData;

		SwPendingStack* pTmp = pPendStack->pNext;
		delete pPendStack;
		pPendStack = pTmp;
		nToken = pPendStack ? pPendStack->nToken : GetSaveToken();
		bPending = SVPAR_ERROR == eState && pPendStack != 0;

		SaveState( nToken );
	}
	else
	{
		// <TH> bzw. <TD> wurde bereits gelesen
		if( pTable->IsOverflowing() )
		{
			SaveState( 0 );
			return;
		}

		if( !pCurTable->GetContext() )
		{
			sal_Bool bTopTable = pTable==pCurTable;

			// die Tabelle besitzt noch keinen Inhalt, d.h. die eigentliche
			// Tabelle muss erst noch angelegt werden

			static sal_uInt16 aWhichIds[] =
			{
				RES_PARATR_SPLIT,	RES_PARATR_SPLIT,
				RES_PAGEDESC,		RES_PAGEDESC,
				RES_BREAK,			RES_BREAK,
				RES_BACKGROUND, 	RES_BACKGROUND,
				RES_KEEP,			RES_KEEP,
				RES_LAYOUT_SPLIT,	RES_LAYOUT_SPLIT,
				RES_FRAMEDIR,		RES_FRAMEDIR,
				0
			};

			SfxItemSet aItemSet( pDoc->GetAttrPool(), aWhichIds );
			SvxCSS1PropertyInfo aPropInfo;

			sal_Bool bStyleParsed = ParseStyleOptions( pCurTable->GetStyle(),
												   pCurTable->GetId(),
												   pCurTable->GetClass(),
												   aItemSet, aPropInfo,
				   								   0, &pCurTable->GetDirection() );
			const SfxPoolItem *pItem = 0;
			if( bStyleParsed )
			{
				if( SFX_ITEM_SET == aItemSet.GetItemState(
										RES_BACKGROUND, sal_False, &pItem ) )
				{
					pCurTable->SetBGBrush( *(const SvxBrushItem *)pItem );
					aItemSet.ClearItem( RES_BACKGROUND );
				}
				if( SFX_ITEM_SET == aItemSet.GetItemState(
										RES_PARATR_SPLIT, sal_False, &pItem ) )
				{
					aItemSet.Put(
						SwFmtLayoutSplit( ((const SvxFmtSplitItem *)pItem)
												->GetValue() ) );
					aItemSet.ClearItem( RES_PARATR_SPLIT );
				}
			}

			// Den linken/rechten Absatzeinzug ermitteln
			sal_uInt16 nLeftSpace = 0;
			sal_uInt16 nRightSpace = 0;
			short nIndent;
			GetMarginsFromContextWithNumBul( nLeftSpace, nRightSpace, nIndent );

			// die aktuelle Position an die wir irgendwann zurueckkehren
			SwPosition *pSavePos = 0;
			sal_Bool bForceFrame = sal_False;
			sal_Bool bAppended = sal_False;
			sal_Bool bParentLFStripped = sal_False;
			if( bTopTable )
			{
				SvxAdjust eTblAdjust = pTable->GetTableAdjust(sal_False);

				// Wenn die Tabelle links oder rechts ausgerichtet ist,
				// oder in einen Rahmen soll, dann kommt sie auch in einen
				// solchen.
				bForceFrame = eTblAdjust == SVX_ADJUST_LEFT ||
							  eTblAdjust == SVX_ADJUST_RIGHT ||
							  pCurTable->HasToFly();

				// Entweder kommt die Tabelle in keinen Rahmen und befindet
				// sich in keinem Rahmen (wird also durch Zellen simuliert),
				// oder es gibt bereits Inhalt an der entsprechenden Stelle.
				ASSERT( !bForceFrame || pCurTable->HasParentSection(),
						"Tabelle im Rahmen hat keine Umgebung!" );
//				SCHOEN WAER'S, aber wie bekommen den Inhalt nicht zurueck
//				in die umgebende Zelle
//				if( bForceFrame && !pCurTable->HasParentSection() )
//				{
//					pCurTable->SetParentContents(
//						InsertTableContents( sal_False, SVX_ADJUST_END ) );
//					pCurTable->SetHasParentSection( sal_True );
//				}

				sal_Bool bAppend = sal_False;
				if( bForceFrame )
				{
					// Wenn die Tabelle in einen Rahmen kommt, muss
					// nur ein neuer Absatz aufgemacht werden, wenn
					// der Absatz Rahmen ohne Umlauf enthaelt.
					bAppend = HasCurrentParaFlys(sal_True);
				}
				else
				{
					// Sonst muss ein neuer Absatz aufgemacht werden,
					// wenn der Absatz nicht leer ist, oder Rahmen
                    // oder text::Bookmarks enthaelt.
					bAppend =
						pPam->GetPoint()->nContent.GetIndex() ||
						HasCurrentParaFlys() ||
						HasCurrentParaBookmarks();
				}
				if( bAppend )
				{
					if( !pPam->GetPoint()->nContent.GetIndex() )
					{
						pDoc->SetTxtFmtColl( *pPam,
							pCSS1Parser->GetTxtCollFromPool(RES_POOLCOLL_STANDARD) );
                        SvxFontHeightItem aFontHeight( 40, 100, RES_CHRATR_FONTSIZE );

						_HTMLAttr* pTmp =
							new _HTMLAttr( *pPam->GetPoint(), aFontHeight );
						aSetAttrTab.Insert( pTmp, aSetAttrTab.Count() );

						aFontHeight.SetWhich( RES_CHRATR_CJK_FONTSIZE );
						pTmp = new _HTMLAttr( *pPam->GetPoint(), aFontHeight );
						aSetAttrTab.Insert( pTmp, aSetAttrTab.Count() );

						aFontHeight.SetWhich( RES_CHRATR_CTL_FONTSIZE );
						pTmp = new _HTMLAttr( *pPam->GetPoint(), aFontHeight );
						aSetAttrTab.Insert( pTmp, aSetAttrTab.Count() );

						pTmp = new _HTMLAttr( *pPam->GetPoint(),
                                            SvxULSpaceItem( 0, 0, RES_UL_SPACE ) );
						aSetAttrTab.Insert( pTmp, 0 ); // ja, 0, weil schon
														// vom Tabellenende vorher
														// was gesetzt sein kann.
					}
					AppendTxtNode( AM_NOSPACE );
					bAppended = sal_True;
				}
				else if( aParaAttrs.Count() )
				{
					if( !bForceFrame )
					{
						// Der Absatz wird gleich hinter die Tabelle
						// verschoben. Deshalb entfernen wir alle harten
						// Attribute des Absatzes

						for( sal_uInt16 i=0; i<aParaAttrs.Count(); i++ )
							aParaAttrs[i]->Invalidate();
					}

					aParaAttrs.Remove( 0, aParaAttrs.Count() );
				}

				pSavePos = new SwPosition( *pPam->GetPoint() );
			}
			else if( pCurTable->HasParentSection() )
			{
				bParentLFStripped = StripTrailingLF() > 0;

				// Absaetze bzw. ueberschriften beeenden
				nOpenParaToken = 0;
				nFontStHeadStart = nFontStMin;

				// die harten Attribute an diesem Absatz werden nie mehr ungueltig
				if( aParaAttrs.Count() )
					aParaAttrs.Remove( 0, aParaAttrs.Count() );
            }
			else
			{
				SaveAttrTab( pTCntxt->aAttrTab );
			}
			bNoParSpace = sal_False;

			// Aktuelle Nummerierung retten und ausschalten.
			pTCntxt->SetNumInfo( GetNumInfo() );
			GetNumInfo().Clear();
			else
			{
				// noch offene Bereiche muessen noch entfernt werden
				if( EndSections( bParentLFStripped ) )
					bParentLFStripped = sal_False;

				if( pCurTable->HasParentSection() )
				{
					// danach entfernen wir ein ggf. zu viel vorhandenen
					// leeren Absatz, aber nur, wenn er schon vor dem
					// entfernen von LFs leer war
					if( !bParentLFStripped )
						StripTrailingPara();

					if( pPostIts )
					{
						// noch vorhandene PostIts an das Ende des jetzt
						// aktuellen Absatzes schieben
						InsertAttrs( *pPostIts );
						delete pPostIts;
						pPostIts = 0;
					}
				}
		SaveState( nToken );

		nToken = FilterToken( nToken );

		ASSERT( pPendStack || !bCallNextToken || pSaveStruct->IsInSection(),
				"Wo ist die Section gebieben?" );
		if( !pPendStack && bCallNextToken && pSaveStruct->IsInSection() )
		{
		case HTML_TABLEHEADER_ON:
		case HTML_TABLEDATA_ON:
		case HTML_TABLEROW_ON:
		case HTML_TABLEROW_OFF:
		case HTML_THEAD_ON:
		case HTML_THEAD_OFF:
		case HTML_TFOOT_ON:
		case HTML_TFOOT_OFF:
		case HTML_TBODY_ON:
		case HTML_TBODY_OFF:
		case HTML_TABLE_OFF:
			SkipToken(-1);
		case HTML_TABLEHEADER_OFF:
		case HTML_TABLEDATA_OFF:
			bDone = sal_True;
			break;
		case HTML_TABLE_ON:
			{
				sal_Bool bTopTable = sal_False;
				sal_Bool bHasToFly = sal_False;
				SvxAdjust eTabAdjust = SVX_ADJUST_END;
				if( !pPendStack )
				{
					// nur wenn eine neue Tabelle aufgemacht wird, aber
					// nicht wenn nach einem Pending in der Tabelle
					// weitergelesen wird!
					pSaveStruct->pTable = pTable;

					// HACK: Eine Section fuer eine Tabelle anlegen, die
					// in einen Rahmen kommt.
					if( !pSaveStruct->IsInSection() )
					{
						// Diese Schleife muss vorwaerts sein, weil die
						// erste Option immer gewinnt.
						sal_Bool bNeedsSection = sal_False;
						const HTMLOptions *pHTMLOptions = GetOptions();
						for( sal_uInt16 i=0; i<pHTMLOptions->Count(); i++ )
						{
							const HTMLOption *pOption = (*pHTMLOptions)[i];
							if( HTML_O_ALIGN==pOption->GetToken() )
							{
								SvxAdjust eAdjust =
									(SvxAdjust)pOption->GetEnum(
											aHTMLPAlignTable, SVX_ADJUST_END );
								bNeedsSection = SVX_ADJUST_LEFT == eAdjust ||
												SVX_ADJUST_RIGHT == eAdjust;
								break;
							}
						}
						if( bNeedsSection )
						{
							pSaveStruct->AddContents(
								InsertTableContents(bHead  ) );
						}
					}
					else
					{
						// Wenn wir mittlerweile in einem Rahmen stehen
						// koennen wir erneut eine echte Tabelle aufmachen.
						// Wir erkennen das daran, dass wir keinen
						// Tabellen-Node mehr finden.
                        bTopTable = (0 ==
                            pPam->GetPoint()->nNode.GetNode().FindTableNode());

						// Wenn im aktuellen Absatz Flys verankert sind,
						// muss die neue Tabelle in einen Rahmen.
						bHasToFly = HasCurrentParaFlys(sal_False,sal_True);
					}

					// in der Zelle kann sich ein Bereich befinden!
					eTabAdjust = aAttrTab.pAdjust
						? ((const SvxAdjustItem&)aAttrTab.pAdjust->GetItem()).
												 GetAdjust()
						: SVX_ADJUST_END;
				}

				HTMLTable *pSubTable = BuildTable( eTabAdjust,
												   bHead,
												   pSaveStruct->IsInSection(),
												   bTopTable, bHasToFly );
				if( SVPAR_PENDING != GetStatus() )
				{
					// nur wenn die Tabelle wirklich zu Ende ist!
					if( pSubTable )
					{
						ASSERT( pSubTable->GetTableAdjust(sal_False)!= SVX_ADJUST_LEFT &&
								pSubTable->GetTableAdjust(sal_False)!= SVX_ADJUST_RIGHT,
								"links oder rechts ausgerichtete Tabellen gehoehren in Rahmen" );


						HTMLTableCnts *pParentContents =
							pSubTable->GetParentContents();
						if( pParentContents )
						{
							ASSERT( !pSaveStruct->IsInSection(),
									"Wo ist die Section geblieben" );

							// Wenn jetzt keine Tabelle kommt haben wir eine
							// Section
							pSaveStruct->AddContents( pParentContents );
						}

						const SwStartNode *pCapStNd =
								pSubTable->GetCaptionStartNode();

						if( pSubTable->GetContext() )
						{
							ASSERT( !pSubTable->GetContext()->GetFrmFmt(),
									"Tabelle steht im Rahmen" );

							if( pCapStNd && pSubTable->IsTopCaption() )
							{
								pSaveStruct->AddContents(
									new HTMLTableCnts(pCapStNd) );
							}

							pSaveStruct->AddContents(
								new HTMLTableCnts(pSubTable) );

							if( pCapStNd && !pSubTable->IsTopCaption() )
							{
								pSaveStruct->AddContents(
									new HTMLTableCnts(pCapStNd) );
							}

							// Jetzt haben wir keine Section mehr
							pSaveStruct->ClearIsInSection();
						}
						else if( pCapStNd )
						{
							// Da wir diese Section nicht mehr loeschen
							// koennen (sie koennte zur erster Box
							// gehoeren), fuegen wir sie ein.
							pSaveStruct->AddContents(
								new HTMLTableCnts(pCapStNd) );

							// Jetzt haben wir keine Section mehr
							pSaveStruct->ClearIsInSection();
						}
					}

					pTable = pSaveStruct->pTable;
				}
			}
			break;

		case HTML_NOBR_ON:
			// HACK fuer MS: Steht das <NOBR> zu beginn der Zelle?
			pSaveStruct->StartNoBreak( *pPam->GetPoint() );
			break;

		case HTML_NOBR_OFF:
				pSaveStruct->EndNoBreak( *pPam->GetPoint() );
			break;

		case HTML_COMMENT:
			// Mit Kommentar-Feldern werden Spaces nicht mehr geloescht
			// ausserdem wollen wir fuer einen Kommentar keine neue Zelle
			// anlegen !!!
			NextToken( nToken );
			break;

		case HTML_MARQUEE_ON:
			if( !pSaveStruct->IsInSection() )
			{
				// eine neue Section anlegen, der PaM steht dann darin
				pSaveStruct->AddContents(
					InsertTableContents( bHead ) );
			}
			bCallNextToken = sal_True;
			NewMarquee( pCurTable );
			break;

		case HTML_TEXTTOKEN:
			// keine Section fuer einen leeren String anlegen
			if( !pSaveStruct->IsInSection() && 1==aToken.Len() &&
				' '==aToken.GetChar(0) )
				break;
		default:
			if( !pSaveStruct->IsInSection() )
			{
				// eine neue Section anlegen, der PaM steht dann darin
				pSaveStruct->AddContents(
					InsertTableContents( bHead ) );
			}

			if( IsParserWorking() || bPending )
				NextToken( nToken );
			break;
		}

		ASSERT( !bPending || !pPendStack,
				"SwHTMLParser::BuildTableCell: Es gibt wieder einen Pend-Stack" );
		bPending = sal_False;
		if( IsParserWorking() )
			SaveState( 0 );

		if( !bDone )
			nToken = GetNextToken();
	}

	if( SVPAR_PENDING == GetStatus() )
	{
		pPendStack = new SwPendingStack( bHead ? HTML_TABLEHEADER_ON
											   : HTML_TABLEDATA_ON, pPendStack );
		pPendStack->pData = pSaveStruct;

		return;
	}

	// Falls der Inhalt der Zelle leer war, muessen wir noch einen
	// leeren Inhalt anlegen. Ausserdem legen wir einen leeren Inhalt
	// an, wenn die Zelle mit einer Tabelle aufgehoert hat und keine
	// COL-Tags hatte (sonst wurde sie wahrscheinlich von uns exportiert,
	// und dann wollen wir natuerlich keinen zusaetzlichen Absatz haben).
	if( !pSaveStruct->GetFirstContents() ||
		(!pSaveStruct->IsInSection() && !pCurTable->HasColTags()) )
	{
		ASSERT( pSaveStruct->GetFirstContents() ||
				!pSaveStruct->IsInSection(),
				"Section oder nicht, das ist hier die Frage" );
		pSaveStruct->CheckNoBreak( *pPam->GetPoint(), pDoc );

		// Alle noch offenen Kontexte beenden. Wir nehmen hier
		// AttrMin, weil nContxtStMin evtl. veraendert wurde.
		// Da es durch EndContext wieder restauriert wird, geht das.
		while( aContexts.Count() > nContextStAttrMin+1 )
		{
			_HTMLAttrContext *pCntxt = PopContext();
			EndContext( pCntxt );
			delete pCntxt;
		}

		// LFs am Absatz-Ende entfernen
		if( StripTrailingLF()==0 && !pPam->GetPoint()->nContent.GetIndex() )
			StripTrailingPara();

        // falls fuer die Zelle eine Ausrichtung gesetzt wurde, muessen
		// wir die beenden
		_HTMLAttrContext *pCntxt = PopContext();
		EndContext( pCntxt );
		delete pCntxt;
	}
	else
	{
		// Alle noch offenen Kontexte beenden
		while( aContexts.Count() > nContextStAttrMin )
		{
			_HTMLAttrContext *pCntxt = PopContext();
			ClearContext( pCntxt );
			delete pCntxt;
		}
	}
	// <TR> wurde bereist gelesen

	if( !IsParserWorking() && !pPendStack )
		return;

	int nToken = 0;
	_RowSaveStruct* pSaveStruct;

	sal_Bool bPending = sal_False;
	if( pPendStack )
	{
		pSaveStruct = (_RowSaveStruct*)pPendStack->pData;

		SwPendingStack* pTmp = pPendStack->pNext;
		delete pPendStack;
		pPendStack = pTmp;
		nToken = pPendStack ? pPendStack->nToken : GetSaveToken();
		bPending = SVPAR_ERROR == eState && pPendStack != 0;

		SaveState( nToken );
	}
	else
	{
		SvxAdjust eAdjust = eGrpAdjust;
        sal_Int16 eVertOri = eGrpVertOri;
		Color aBGColor;
		String aBGImage, aStyle, aId, aClass;
		sal_Bool bBGColor = sal_False;
		pSaveStruct = new _RowSaveStruct;

		if( bReadOptions )
		{
			const HTMLOptions *pHTMLOptions = GetOptions();
			for( sal_uInt16 i = pHTMLOptions->Count(); i; )
			{
				const HTMLOption *pOption = (*pHTMLOptions)[--i];
				switch( pOption->GetToken() )
				{
				case HTML_O_ID:
					aId = pOption->GetString();
					break;
				case HTML_O_ALIGN:
					eAdjust = (SvxAdjust)pOption->GetEnum(
                                    aHTMLPAlignTable, static_cast< sal_uInt16 >(eAdjust) );
					break;
				case HTML_O_VALIGN:
                    eVertOri = pOption->GetEnum(
                                    aHTMLTblVAlignTable, eVertOri );
					break;
				case HTML_O_BGCOLOR:
					// Leere BGCOLOR bei <TABLE>, <TR> und <TD>/<TH> wie Netsc.
					// ignorieren, bei allen anderen Tags *wirklich* nicht.
					if( pOption->GetString().Len() )
					{
						pOption->GetColor( aBGColor );
						bBGColor = sal_True;
					}
					break;
				case HTML_O_BACKGROUND:
					aBGImage = pOption->GetString();
					break;
				case HTML_O_STYLE:
					aStyle = pOption->GetString();
					break;
				case HTML_O_CLASS:
					aClass= pOption->GetString();
					break;
				}
			}
		}

		if( aId.Len() )
			InsertBookmark( aId );

		SvxBrushItem *pBrushItem =
			CreateBrushItem( bBGColor ? &aBGColor : 0, aBGImage, aStyle,
							 aId, aClass );
		pCurTable->OpenRow( eAdjust, eVertOri, pBrushItem );
		// ist beim ersten GetNextToken schon pending, muss bei
		// wiederaufsetzen auf jeden Fall neu gelesen werden!
		SaveState( 0 );
	}

	if( !nToken )
		nToken = GetNextToken();	// naechstes Token

	sal_Bool bDone = sal_False;
	while( (IsParserWorking() && !bDone) || bPending )
	{
		SaveState( nToken );

		nToken = FilterToken( nToken );

		ASSERT( pPendStack || !bCallNextToken ||
				pCurTable->GetContext() || pCurTable->HasParentSection(),
				"Wo ist die Section gebieben?" );
		if( !pPendStack && bCallNextToken &&
			(pCurTable->GetContext() || pCurTable->HasParentSection()) )
		{
			// NextToken direkt aufrufen (z.B. um den Inhalt von
			// Floating-Frames oder Applets zu ignorieren)
			NextToken( nToken );
		}
		else switch( nToken )
		{
		case HTML_TABLE_ON:
			if( !pCurTable->GetContext()  )
			{
				SkipToken( -1 );
				bDone = sal_True;
			}
//			else
//			{
//				NextToken( nToken );
//			}
			break;
		case HTML_TABLEROW_ON:
		case HTML_THEAD_ON:
		case HTML_THEAD_OFF:
		case HTML_TBODY_ON:
		case HTML_TBODY_OFF:
		case HTML_TFOOT_ON:
		case HTML_TFOOT_OFF:
		case HTML_TABLE_OFF:
			SkipToken( -1 );
		case HTML_TABLEROW_OFF:
			bDone = sal_True;
			break;
		case HTML_TABLEHEADER_ON:
		case HTML_TABLEDATA_ON:
			BuildTableCell( pCurTable, sal_True, HTML_TABLEHEADER_ON==nToken );
			if( SVPAR_PENDING != GetStatus() )
			{
				pSaveStruct->bHasCells = sal_True;
				bDone = pTable->IsOverflowing();
			}
			break;
		case HTML_CAPTION_ON:
			BuildTableCaption( pCurTable );
			bDone = pTable->IsOverflowing();
			break;
		case HTML_CAPTION_OFF:
		case HTML_TABLEHEADER_OFF:
		case HTML_TABLEDATA_OFF:
		case HTML_COLGROUP_ON:
		case HTML_COLGROUP_OFF:
		case HTML_COL_ON:
		case HTML_COL_OFF:
			// wo keine Zelle anfing kann auch keine aufhoeren, oder?
			// und die ganzen anderen Tokens haben hier auch nicht zu
			// suchen und machen nur die Tabelle kaputt
			break;
		pPendStack = new SwPendingStack( HTML_TABLEROW_ON, pPendStack );
		pCurTable->CloseRow( !pSaveStruct->bHasCells );
		delete pSaveStruct;
	}

	// wir stehen jetzt (wahrscheinlich) vor <TR> oder </TABLE>
}

void SwHTMLParser::BuildTableSection( HTMLTable *pCurTable,
									  sal_Bool bReadOptions,
									  sal_Bool bHead )
{
	// <THEAD>, <TBODY> bzw. <TFOOT> wurde bereits gelesen
	if( !IsParserWorking() && !pPendStack )
		return;

	int nToken = 0;
	sal_Bool bPending = sal_False;
	_RowSaveStruct* pSaveStruct;

	if( pPendStack )
	{
		pSaveStruct = (_RowSaveStruct*)pPendStack->pData;

		SwPendingStack* pTmp = pPendStack->pNext;
		delete pPendStack;
		pPendStack = pTmp;
		nToken = pPendStack ? pPendStack->nToken : GetSaveToken();
		bPending = SVPAR_ERROR == eState && pPendStack != 0;

		SaveState( nToken );
	}
	else
	{
		pSaveStruct = new _RowSaveStruct;

		if( bReadOptions )
		{
			const HTMLOptions *pHTMLOptions = GetOptions();
			for( sal_uInt16 i = pHTMLOptions->Count(); i; )
			{
				const HTMLOption *pOption = (*pHTMLOptions)[--i];
				switch( pOption->GetToken() )
				{
				case HTML_O_ID:
					InsertBookmark( pOption->GetString() );
					break;
				case HTML_O_ALIGN:
					pSaveStruct->eAdjust =
						(SvxAdjust)pOption->GetEnum( aHTMLPAlignTable,
                                                     static_cast< sal_uInt16 >(pSaveStruct->eAdjust) );
					break;
				case HTML_O_VALIGN:
					pSaveStruct->eVertOri =
                        pOption->GetEnum( aHTMLTblVAlignTable,
                                          pSaveStruct->eVertOri );
					break;
				}
			}
		}

		// ist beim ersten GetNextToken schon pending, muss bei
		// wiederaufsetzen auf jeden Fall neu gelesen werden!
		SaveState( 0 );
	}

	if( !nToken )
		nToken = GetNextToken();	// naechstes Token

	sal_Bool bDone = sal_False;
	while( (IsParserWorking() && !bDone) || bPending )
	{
		SaveState( nToken );

		nToken = FilterToken( nToken );

		ASSERT( pPendStack || !bCallNextToken ||
				pCurTable->GetContext() || pCurTable->HasParentSection(),
				"Wo ist die Section gebieben?" );
		if( !pPendStack && bCallNextToken &&
			(pCurTable->GetContext() || pCurTable->HasParentSection()) )
		{
			// NextToken direkt aufrufen (z.B. um den Inhalt von
			// Floating-Frames oder Applets zu ignorieren)
			NextToken( nToken );
		}
		else switch( nToken )
		{
		case HTML_TABLE_ON:
			if( !pCurTable->GetContext()  )
			{
				SkipToken( -1 );
				bDone = sal_True;
			}
//			else
//			{
//				NextToken( nToken );
//			}
			break;
		case HTML_THEAD_ON:
		case HTML_TFOOT_ON:
		case HTML_TBODY_ON:
		case HTML_TABLE_OFF:
			SkipToken( -1 );
		case HTML_THEAD_OFF:
		case HTML_TBODY_OFF:
		case HTML_TFOOT_OFF:
			bDone = sal_True;
			break;
		case HTML_CAPTION_ON:
			BuildTableCaption( pCurTable );
			bDone = pTable->IsOverflowing();
			break;
		case HTML_CAPTION_OFF:
			break;
		case HTML_TABLEHEADER_ON:
		case HTML_TABLEDATA_ON:
			SkipToken( -1 );
			BuildTableRow( pCurTable, sal_False, pSaveStruct->eAdjust,
						   pSaveStruct->eVertOri );
			bDone = pTable->IsOverflowing();
			break;
		case HTML_TABLEROW_ON:
			BuildTableRow( pCurTable, sal_True,	pSaveStruct->eAdjust,
						   pSaveStruct->eVertOri );
			bDone = pTable->IsOverflowing();
			break;
		case HTML_MULTICOL_ON:
			// spaltige Rahmen koennen wir hier leider nicht einfuegen
			break;
		case HTML_FORM_ON:
			NewForm( sal_False );	// keinen neuen Absatz aufmachen!
			break;
		case HTML_FORM_OFF:
			EndForm( sal_False );	// keinen neuen Absatz aufmachen!
			break;
		case HTML_TEXTTOKEN:
			// Blank-Strings sind Folge von CR+LF und kein Text
			if( (pCurTable->GetContext() ||
				 !pCurTable->HasParentSection()) &&
				1==aToken.Len() && ' '==aToken.GetChar(0) )
				break;
		default:
			pCurTable->MakeParentContents();
			NextToken( nToken );
		}

		ASSERT( !bPending || !pPendStack,
				"SwHTMLParser::BuildTableSection: Es gibt wieder einen Pend-Stack" );
		bPending = sal_False;
		if( IsParserWorking() )
			SaveState( 0 );

		if( !bDone )
			nToken = GetNextToken();
	}

	if( SVPAR_PENDING == GetStatus() )
	{
		pPendStack = new SwPendingStack( bHead ? HTML_THEAD_ON
											   : HTML_TBODY_ON, pPendStack );
		pPendStack->pData = pSaveStruct;
	}
	else
	{
		pCurTable->CloseSection( bHead );
		delete pSaveStruct;
	}

	// wir stehen jetzt (wahrscheinlich) vor <TBODY>,... oder </TABLE>
}


inline _TblColGrpSaveStruct::_TblColGrpSaveStruct() :
	nColGrpSpan( 1 ), nColGrpWidth( 0 ),
	bRelColGrpWidth( sal_False ), eColGrpAdjust( SVX_ADJUST_END ),
    eColGrpVertOri( text::VertOrientation::TOP )
{}


inline void _TblColGrpSaveStruct::CloseColGroup( HTMLTable *pTable )
{
	pTable->CloseColGroup( nColGrpSpan, nColGrpWidth,
							bRelColGrpWidth, eColGrpAdjust,	eColGrpVertOri );
}

void SwHTMLParser::BuildTableColGroup( HTMLTable *pCurTable,
									   sal_Bool bReadOptions )
{
	// <COLGROUP> wurde bereits gelesen, wenn bReadOptions

	if( !IsParserWorking() && !pPendStack )
		return;

	int nToken = 0;
	sal_Bool bPending = sal_False;
	_TblColGrpSaveStruct* pSaveStruct;

	if( pPendStack )
	{
		pSaveStruct = (_TblColGrpSaveStruct*)pPendStack->pData;

		SwPendingStack* pTmp = pPendStack->pNext;
		delete pPendStack;
		pPendStack = pTmp;
		nToken = pPendStack ? pPendStack->nToken : GetSaveToken();
		bPending = SVPAR_ERROR == eState && pPendStack != 0;

		SaveState( nToken );
	}
	else
	{

		pSaveStruct = new _TblColGrpSaveStruct;
		if( bReadOptions )
		{
			const HTMLOptions *pColGrpOptions = GetOptions();
			for( sal_uInt16 i = pColGrpOptions->Count(); i; )
			{
				const HTMLOption *pColGrpOption = (*pColGrpOptions)[--i];
				switch( pColGrpOption->GetToken() )
				{
				case HTML_O_ID:
					InsertBookmark( pColGrpOption->GetString() );
					break;
				case HTML_O_SPAN:
					pSaveStruct->nColGrpSpan = (sal_uInt16)pColGrpOption->GetNumber();
					break;
				case HTML_O_WIDTH:
					pSaveStruct->nColGrpWidth = (sal_uInt16)pColGrpOption->GetNumber();
					pSaveStruct->bRelColGrpWidth =
						(pColGrpOption->GetString().Search('*') != STRING_NOTFOUND);
					break;
				case HTML_O_ALIGN:
					pSaveStruct->eColGrpAdjust =
						(SvxAdjust)pColGrpOption->GetEnum( aHTMLPAlignTable,
                                                static_cast< sal_uInt16 >(pSaveStruct->eColGrpAdjust) );
					break;
				case HTML_O_VALIGN:
					pSaveStruct->eColGrpVertOri =
                        pColGrpOption->GetEnum( aHTMLTblVAlignTable,
                                                pSaveStruct->eColGrpVertOri );
					break;
				}
			}
		}
		// ist beim ersten GetNextToken schon pending, muss bei
		// wiederaufsetzen auf jeden Fall neu gelesen werden!
		SaveState( 0 );
	}

	if( !nToken )
		nToken = GetNextToken();	// naechstes Token

	sal_Bool bDone = sal_False;
	while( (IsParserWorking() && !bDone) || bPending )
	{
		SaveState( nToken );

		nToken = FilterToken( nToken );

		else switch( nToken )
		{
//			else
//			{
//				NextToken( nToken );
//			}
			break;
		case HTML_COLGROUP_ON:
		case HTML_THEAD_ON:
		case HTML_TFOOT_ON:
		case HTML_TBODY_ON:
		case HTML_TABLEROW_ON:
		case HTML_TABLE_OFF:
			SkipToken( -1 );
		case HTML_COLGROUP_OFF:
			bDone = sal_True;
			break;
		case HTML_COL_ON:
			{
				sal_uInt16 nColSpan = 1;
				sal_uInt16 nColWidth = pSaveStruct->nColGrpWidth;
				sal_Bool bRelColWidth = pSaveStruct->bRelColGrpWidth;
				SvxAdjust eColAdjust = pSaveStruct->eColGrpAdjust;
                sal_Int16 eColVertOri = pSaveStruct->eColGrpVertOri;

				const HTMLOptions *pColOptions = GetOptions();
				for( sal_uInt16 i = pColOptions->Count(); i; )
				{
					const HTMLOption *pColOption = (*pColOptions)[--i];
					switch( pColOption->GetToken() )
					{
					case HTML_O_ID:
						InsertBookmark( pColOption->GetString() );
						break;
					case HTML_O_SPAN:
						nColSpan = (sal_uInt16)pColOption->GetNumber();
						break;
					case HTML_O_WIDTH:
						nColWidth = (sal_uInt16)pColOption->GetNumber();
						bRelColWidth =
							(pColOption->GetString().Search('*') != STRING_NOTFOUND);
						break;
					case HTML_O_ALIGN:
						eColAdjust =
							(SvxAdjust)pColOption->GetEnum( aHTMLPAlignTable,
                                                            static_cast< sal_uInt16 >(eColAdjust) );
						break;
					case HTML_O_VALIGN:
						eColVertOri =
                            pColOption->GetEnum( aHTMLTblVAlignTable,
                                                        eColVertOri );
						break;
					}
				}
				pCurTable->InsertCol( nColSpan, nColWidth, bRelColWidth,
									  eColAdjust, eColVertOri );

				// die Angaben in <COLGRP> sollen ignoriert werden, wenn
				// <COL>-Elemente existieren
				pSaveStruct->nColGrpSpan = 0;
			}
			break;
		case HTML_COL_OFF:
			break;		// Ignorieren
		case HTML_MULTICOL_ON:
			// spaltige Rahmen koennen wir hier leider nicht einfuegen
			break;
		case HTML_TEXTTOKEN:
			if( (pCurTable->GetContext() ||
				 !pCurTable->HasParentSection()) &&
				1==aToken.Len() && ' '==aToken.GetChar(0) )
				break;
		default:
			pCurTable->MakeParentContents();
			NextToken( nToken );
		}

		ASSERT( !bPending || !pPendStack,
				"SwHTMLParser::BuildTableColGrp: Es gibt wieder einen Pend-Stack" );
		bPending = sal_False;
		if( IsParserWorking() )
			SaveState( 0 );

		if( !bDone )
			nToken = GetNextToken();
	}

	if( SVPAR_PENDING == GetStatus() )
	{
		pPendStack = new SwPendingStack( HTML_COL_ON, pPendStack );
		pPendStack->pData = pSaveStruct;
	}
	else
	{
		pSaveStruct->CloseColGroup( pCurTable );
		delete pSaveStruct;
	}
}


_CaptionSaveStruct::~_CaptionSaveStruct()
{}

void SwHTMLParser::BuildTableCaption( HTMLTable *pCurTable )
{
	// <CAPTION> wurde bereits gelesen

	if( !IsParserWorking() && !pPendStack )
		return;

	int nToken = 0;
	_CaptionSaveStruct* pSaveStruct;

	if( pPendStack )
	{
		pSaveStruct = (_CaptionSaveStruct*)pPendStack->pData;

		SwPendingStack* pTmp = pPendStack->pNext;
		delete pPendStack;
		pPendStack = pTmp;
		nToken = pPendStack ? pPendStack->nToken : GetSaveToken();
		ASSERT( !pPendStack, "Wo kommt hier ein Pending-Stack her?" );

		SaveState( nToken );
	}
	else
	{
		if( pTable->IsOverflowing() )
		{
			SaveState( 0 );
			return;
		}

		sal_Bool bTop = sal_True;
		const HTMLOptions *pHTMLOptions = GetOptions();
		for ( sal_uInt16 i = pHTMLOptions->Count(); i; )
		{
			const HTMLOption *pOption = (*pHTMLOptions)[--i];
			if( HTML_O_ALIGN == pOption->GetToken() )
			{
				if( pOption->GetString().EqualsIgnoreCaseAscii(OOO_STRING_SVTOOLS_HTML_VA_bottom))
					bTop = sal_False;
			}
		}

		// Alte PaM-Position retten.
		pSaveStruct = new _CaptionSaveStruct( *this, *pPam->GetPoint() );

		// Eine Text-Section im Icons-Bereich als Container fuer die
		// Ueberschrift anlegen und PaM dort reinstellen.
		const SwStartNode *pStNd;
		if( pTable == pCurTable )
			pStNd = InsertTempTableCaptionSection();
		else
			pStNd = InsertTableSection( RES_POOLCOLL_TEXT );

		_HTMLAttrContext *pCntxt = new _HTMLAttrContext( HTML_CAPTION_ON );

		// Tabellen-Ueberschriften sind immer zentriert.
        NewAttr( &aAttrTab.pAdjust, SvxAdjustItem(SVX_ADJUST_CENTER, RES_PARATR_ADJUST) );

		_HTMLAttrs &rAttrs = pCntxt->GetAttrs();
		rAttrs.Insert( aAttrTab.pAdjust, rAttrs.Count() );

		PushContext( pCntxt );

		// StartNode der Section an der Tabelle merken.
		pCurTable->SetCaption( pStNd, bTop );

		// ist beim ersten GetNextToken schon pending, muss bei
		// wiederaufsetzen auf jeden Fall neu gelesen werden!
		SaveState( 0 );
	}

	if( !nToken )
		nToken = GetNextToken();	// naechstes Token

	// </CAPTION> wird laut DTD benoetigt
	sal_Bool bDone = sal_False;
	while( IsParserWorking() && !bDone )
	{
		SaveState( nToken );

		nToken = FilterToken( nToken );

		switch( nToken )
		{
		case HTML_TABLE_ON:
			if( !pPendStack )
			{
				pSaveStruct->pTable = pTable;
				sal_Bool bHasToFly = pSaveStruct->pTable!=pCurTable;
				BuildTable( pCurTable->GetTableAdjust( sal_True ),
							sal_False, sal_True, sal_True, bHasToFly );
			}
			if( SVPAR_PENDING != GetStatus() )
			{
				pTable = pSaveStruct->pTable;
			}
			break;
		case HTML_TABLE_OFF:
		case HTML_COLGROUP_ON:
		case HTML_THEAD_ON:
		case HTML_TFOOT_ON:
		case HTML_TBODY_ON:
		case HTML_TABLEROW_ON:
			SkipToken( -1 );
			bDone = sal_True;
			break;

		case HTML_CAPTION_OFF:
			bDone = sal_True;
			break;
		default:
			int nNxtToken = nToken;
			if( pPendStack )
			{
				SwPendingStack* pTmp = pPendStack->pNext;
				delete pPendStack;
				pPendStack = pTmp;

				ASSERT( !pTmp, "weiter kann es nicht gehen!" );
				nNxtToken = 0;	// neu lesen
			}

			if( IsParserWorking() )
				NextToken( nToken );
			break;
		}

		pPendStack = new SwPendingStack( HTML_CAPTION_ON, pPendStack );
		pPendStack->pData = pSaveStruct;
		return;
	}

	// Alle noch offenen Kontexte beenden
	while( aContexts.Count() > nContextStAttrMin+1 )
	{
		_HTMLAttrContext *pCntxt = PopContext();
		EndContext( pCntxt );
		delete pCntxt;
	}

	// LF am Absatz-Ende entfernen
	sal_Bool bLFStripped = StripTrailingLF() > 0;

	if( pTable==pCurTable )
	{
		// Beim spaeteren verschieben der Beschriftung vor oder hinter
		// die Tabelle wird der letzte Absatz nicht mitverschoben.
		// Deshalb muss sich am Ende der Section immer ein leerer
		// Absatz befinden.
		if( pPam->GetPoint()->nContent.GetIndex() || bLFStripped )
			AppendTxtNode( AM_NOSPACE );
	}
	else
	{
		// LFs am Absatz-Ende entfernen
		if( !pPam->GetPoint()->nContent.GetIndex() && !bLFStripped )
			StripTrailingPara();
	}

	// falls fuer die Zelle eine Ausrichtung gesetzt wurde, muessen
	// wir die beenden
	_HTMLAttrContext *pCntxt = PopContext();
	EndContext( pCntxt );
	delete pCntxt;

	SetAttr( sal_False );



HTMLTableOptions::HTMLTableOptions( const HTMLOptions *pOptions,
									SvxAdjust eParentAdjust ) :
	nCols( 0 ),
	nWidth( 0 ), nHeight( 0 ),
	nCellPadding( USHRT_MAX ), nCellSpacing( USHRT_MAX ),
	nBorder( USHRT_MAX ),
	nHSpace( 0 ), nVSpace( 0 ),
    eAdjust( eParentAdjust ), eVertOri( text::VertOrientation::CENTER ),
	eFrame( HTML_TF_VOID ), eRules( HTML_TR_NONE ),
	bPrcWidth( sal_False ),
	bTableAdjust( sal_False ),
	bBGColor( sal_False ),
	aBorderColor( COL_GRAY )
{
	sal_Bool bBorderColor = sal_False;
	sal_Bool bHasFrame = sal_False, bHasRules = sal_False;

	for( sal_uInt16 i = pOptions->Count(); i; )
	{
		const HTMLOption *pOption = (*pOptions)[--i];
		switch( pOption->GetToken() )
		{
		case HTML_O_ID:
			aId = pOption->GetString();
			break;
		case HTML_O_COLS:
			nCols = (sal_uInt16)pOption->GetNumber();
			break;
		case HTML_O_WIDTH:
			nWidth = (sal_uInt16)pOption->GetNumber();
			bPrcWidth = (pOption->GetString().Search('%') != STRING_NOTFOUND);
			if( bPrcWidth && nWidth>100 )
				nWidth = 100;
			break;
		case HTML_O_HEIGHT:
			nHeight = (sal_uInt16)pOption->GetNumber();
			if( pOption->GetString().Search('%') != STRING_NOTFOUND )
				nHeight = 0;	// keine %-Angaben benutzen!!!
			break;
		case HTML_O_CELLPADDING:
			nCellPadding = (sal_uInt16)pOption->GetNumber();
			break;
		case HTML_O_CELLSPACING:
			nCellSpacing = (sal_uInt16)pOption->GetNumber();
			break;
		case HTML_O_ALIGN:
			{
                sal_uInt16 nAdjust = static_cast< sal_uInt16 >(eAdjust);
				if( pOption->GetEnum( nAdjust, aHTMLPAlignTable ) )
				{
					eAdjust = (SvxAdjust)nAdjust;
					bTableAdjust = sal_True;
				}
			}
			break;
		case HTML_O_VALIGN:
            eVertOri = pOption->GetEnum( aHTMLTblVAlignTable, eVertOri );
			break;
		case HTML_O_BORDER:
			// BORDER und BORDER=BORDER wie BORDER=1 behandeln
			if( pOption->GetString().Len() &&
				!pOption->GetString().EqualsIgnoreCaseAscii(OOO_STRING_SVTOOLS_HTML_O_border) )
				nBorder = (sal_uInt16)pOption->GetNumber();
			else
				nBorder = 1;

			if( !bHasFrame )
				eFrame = ( nBorder ? HTML_TF_BOX : HTML_TF_VOID );
			if( !bHasRules )
				eRules = ( nBorder ? HTML_TR_ALL : HTML_TR_NONE );
			break;
		case HTML_O_FRAME:
			eFrame = pOption->GetTableFrame();
			bHasFrame = sal_True;
			break;
		case HTML_O_RULES:
			eRules = pOption->GetTableRules();
			bHasRules = sal_True;
			break;
		case HTML_O_BGCOLOR:
			// Leere BGCOLOR bei <TABLE>, <TR> und <TD>/<TH> wie Netscape
			// ignorieren, bei allen anderen Tags *wirklich* nicht.
			if( pOption->GetString().Len() )
			{
				pOption->GetColor( aBGColor );
				bBGColor = sal_True;
			}
			break;
		case HTML_O_BACKGROUND:
			aBGImage = pOption->GetString();
			break;
		case HTML_O_BORDERCOLOR:
			pOption->GetColor( aBorderColor );
			bBorderColor = sal_True;
			break;
		case HTML_O_BORDERCOLORDARK:
			if( !bBorderColor )
				pOption->GetColor( aBorderColor );
			break;
		case HTML_O_STYLE:
			aStyle = pOption->GetString();
			break;
		case HTML_O_CLASS:
			aClass = pOption->GetString();
			break;
		case HTML_O_DIR:
			aDir = pOption->GetString();
			break;
		case HTML_O_HSPACE:
			nHSpace = (sal_uInt16)pOption->GetNumber();
			break;
		case HTML_O_VSPACE:
			nVSpace = (sal_uInt16)pOption->GetNumber();
			break;
		}
	}

	if( nCols && !nWidth )
	{
		nWidth = 100;
		bPrcWidth = sal_True;
	}

	// Wenn BORDER=0 oder kein BORDER gegeben ist, dann darf es auch
	// keine Umrandung geben
	if( 0==nBorder || USHRT_MAX==nBorder )
	{
		eFrame = HTML_TF_VOID;
		eRules = HTML_TR_NONE;
	}
}


